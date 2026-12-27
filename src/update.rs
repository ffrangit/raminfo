use std::{
    env,
    fs::{self, DirBuilder, File, OpenOptions},
    io::{self, IsTerminal, Read, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::Deserialize;

const SECONDS_PER_DAY: u64 = 86_400;
const MAX_RESPONSE_BYTES: u64 = 64 * 1024;
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Check {
    Pending,
    Ahead,
    NoUpdate,
    Failed,
}

impl Check {
    fn bytes(self) -> &'static [u8] {
        match self {
            Self::Pending => b"",
            Self::Ahead => b"ahead",
            Self::NoUpdate => b"current",
            Self::Failed => b"failed",
        }
    }

    fn read(path: &Path) -> Self {
        let mut bytes = Vec::new();
        if File::open(path)
            .and_then(|file| file.take(8).read_to_end(&mut bytes))
            .is_err()
        {
            return Self::Failed;
        }
        [Self::Pending, Self::Ahead, Self::NoUpdate]
            .into_iter()
            .find(|state| state.bytes() == bytes)
            .unwrap_or(Self::Failed)
    }
}

pub(super) fn notify() {
    let Some(revision) = option_env!("RAMINFO_BUILD_COMMIT").filter(|id| valid_revision(id)) else {
        return;
    };
    if env::var_os("RAMINFO_NO_UPDATE_CHECK").is_some()
        || env::var_os("SUDO_UID").is_some()
        || !io::stdin().is_terminal()
        || !io::stdout().is_terminal()
        || !io::stderr().is_terminal()
        || !fs::read_to_string("/proc/self/status").is_ok_and(|status| unprivileged(&status))
    {
        return;
    }

    let cache = absolute_env_path("XDG_CACHE_HOME")
        .or_else(|| absolute_env_path("HOME").map(|home| home.join(".cache")));
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    if let (Some(cache), Ok(now)) = (cache, now) {
        let day = now.as_secs() / SECONDS_PER_DAY;
        if check_today(&cache.join("raminfo"), revision, day, fetch_update) == Check::Ahead {
            let _ = writeln!(
                io::stderr().lock(),
                "Hay una actualización de raminfo. Desde el repositorio, ejecuta ./install.sh --update."
            );
        }
    }
}

fn absolute_env_path(name: &str) -> Option<PathBuf> {
    env::var_os(name)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
}

fn valid_revision(revision: &str) -> bool {
    revision.len() == 40 && revision.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn unprivileged(status: &str) -> bool {
    let Some(ids) = status.lines().find_map(|line| line.strip_prefix("Uid:")) else {
        return false;
    };
    let mut ids = ids.split_whitespace();
    let Some(real) = ids.next().and_then(|id| id.parse::<u32>().ok()) else {
        return false;
    };
    real != 0 && ids.clone().count() == 3 && ids.all(|id| id.parse::<u32>() == Ok(real))
}

fn check_today(dir: &Path, revision: &str, day: u64, fetch: impl FnOnce(&str) -> Check) -> Check {
    if DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)
        .is_err()
    {
        return Check::Failed;
    }

    let path = dir.join(format!("check-{day}-{revision}"));
    // The empty file reserves the daily check, including for older clients.
    match OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)
    {
        Ok(mut cache) => {
            remove_expired_checks(dir, day);
            let status = fetch(revision);
            let _ = cache.write_all(status.bytes());
            status
        }
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Check::read(&path),
        Err(_) => Check::Failed,
    }
}

fn remove_expired_checks(dir: &Path, today: u64) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some((day, revision)) = name
            .to_str()
            .and_then(|name| name.strip_prefix("check-"))
            .and_then(|name| name.split_once('-'))
        else {
            continue;
        };
        if valid_revision(revision) && day.parse::<u64>().is_ok_and(|day| day < today) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

fn fetch_update(revision: &str) -> Check {
    // GitHub solo incluye los parches de archivos en la primera página.
    let url = format!(
        "https://api.github.com/repos/ffrangit/raminfo/compare/{revision}...main?per_page=1&page=2"
    );
    let Ok(mut child) = Command::new("curl")
        .args([
            "-q",
            "--proto",
            "=https",
            "--fail",
            "--silent",
            "--connect-timeout",
            "1",
            "--max-time",
            "2",
            "--user-agent",
            "raminfo",
            "--header",
            "Accept: application/vnd.github+json",
            "--header",
            "X-GitHub-Api-Version: 2022-11-28",
            "--",
            &url,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return Check::Failed;
    };
    let mut response = Vec::new();
    let complete = child.stdout.take().is_some_and(|stdout| {
        stdout
            .take(MAX_RESPONSE_BYTES + 1)
            .read_to_end(&mut response)
            .is_ok()
            && response.len() as u64 <= MAX_RESPONSE_BYTES
    });
    if !complete {
        let _ = child.kill();
    }
    if child.wait().is_ok_and(|status| status.success()) && complete {
        comparison_status(&response)
    } else {
        Check::Failed
    }
}

fn comparison_status(response: &[u8]) -> Check {
    #[derive(Deserialize)]
    struct Comparison {
        ahead_by: u64,
        behind_by: u64,
    }
    match serde_json::from_slice::<Comparison>(response) {
        Ok(comparison) if comparison.ahead_by > 0 && comparison.behind_by == 0 => Check::Ahead,
        Ok(_) => Check::NoUpdate,
        Err(_) => Check::Failed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REVISION: &str = "0123456789abcdef0123456789abcdef01234567";

    #[test]
    fn only_a_remote_descendant_is_an_update() {
        for (body, expected) in [
            (r#"{"ahead_by":1,"behind_by":0}"#, Check::Ahead),
            (r#"{"ahead_by":0,"behind_by":0}"#, Check::NoUpdate),
            (r#"{"ahead_by":0,"behind_by":1}"#, Check::NoUpdate),
            (r#"{"ahead_by":1,"behind_by":1}"#, Check::NoUpdate),
            (r#"{"message":"rate limit"}"#, Check::Failed),
        ] {
            assert_eq!(comparison_status(body.as_bytes()), expected);
        }
        assert!(valid_revision(REVISION));
        assert!(!valid_revision("main"));
        assert!(!valid_revision(&"g".repeat(40)));
    }

    #[test]
    fn uid_check_requires_a_regular_unprivileged_process() {
        assert!(unprivileged(
            "Name:\traminfo\nUid:\t1000\t1000\t1000\t1000\n"
        ));
        assert!(!unprivileged("Uid:\t0\t0\t0\t0\n"));
        assert!(!unprivileged("Uid:\t1000\t0\t0\t0\n"));
        assert!(!unprivileged("Uid:\t1000\t1000\n"));
        assert!(!unprivileged(""));
    }

    #[test]
    fn reserves_one_check_per_day_and_preserves_failures() {
        let dir = env::temp_dir().join(format!("raminfo-update-{:016x}", fastrand::u64(..)));
        for (day, expected) in [
            (20, Check::Ahead),
            (21, Check::NoUpdate),
            (22, Check::Failed),
        ] {
            let result = check_today(&dir, REVISION, day, |revision| {
                assert_eq!(revision, REVISION);
                assert_eq!(
                    check_today(&dir, REVISION, day, |_| panic!("already checking")),
                    Check::Pending
                );
                expected
            });
            assert_eq!(result, expected);
            assert_eq!(
                check_today(&dir, REVISION, day, |_| panic!("already checked")),
                expected
            );
            assert_eq!(
                fs::read(dir.join(format!("check-{day}-{REVISION}"))).unwrap(),
                expected.bytes()
            );
            assert!(!dir.join(format!("check-{}-{REVISION}", day - 1)).exists());
        }
        fs::remove_dir_all(dir).unwrap();
    }
}
