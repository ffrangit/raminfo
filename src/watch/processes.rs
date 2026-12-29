use std::{
    cmp::Reverse,
    fs, io,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

pub(super) const LIMIT: usize = 10;

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Process {
    pub(super) pid: u32,
    pub(super) name: String,
    pub(super) rss_bytes: u64,
}

pub(super) fn read_ranked(procfs: &Path, cancelled: &AtomicBool) -> io::Result<Vec<Process>> {
    let mut processes = Vec::new();
    for entry in fs::read_dir(procfs)? {
        if cancelled.load(Ordering::Relaxed) {
            return Ok(Vec::new());
        }
        let entry = entry?;
        let name = entry.file_name();
        let Some(pid) = name
            .to_str()
            .filter(|name| name.bytes().all(|byte| byte.is_ascii_digit()))
            .and_then(|name| name.parse::<u32>().ok())
        else {
            continue;
        };
        if let Ok(status) = fs::read(entry.path().join("status")) {
            if let Some(process) = parse_status(pid, &status) {
                processes.push(process);
            }
        }
    }
    processes.sort_unstable_by_key(|process| (Reverse(process.rss_bytes), process.pid));
    processes.truncate(LIMIT);
    Ok(processes)
}

fn parse_status(pid: u32, status: &[u8]) -> Option<Process> {
    let text = String::from_utf8_lossy(status);
    let mut name = None;
    let mut rss_bytes = None;
    for line in text.lines() {
        if let Some(value) = line.strip_prefix("Name:\t") {
            name = Some(value);
        } else if let Some(value) = line.strip_prefix("VmRSS:") {
            let mut parts = value.split_ascii_whitespace();
            let value = parts.next()?.parse::<u64>().ok()?;
            if parts.next() != Some("kB") || parts.next().is_some() {
                return None;
            }
            rss_bytes = Some(value.checked_mul(1024)?);
        }
        if let (Some(name), Some(rss_bytes)) = (name, rss_bytes) {
            return Some(Process {
                pid,
                name: name.to_owned(),
                rss_bytes,
            });
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    struct ProcFixture(PathBuf);

    impl ProcFixture {
        fn new() -> Self {
            let path =
                std::env::temp_dir().join(format!("raminfo-proc-{:016x}", fastrand::u64(..)));
            fs::create_dir(&path).unwrap();
            Self(path)
        }

        fn status(&self, directory: &str, contents: &[u8]) {
            let path = self.0.join(directory);
            fs::create_dir(&path).unwrap();
            fs::write(path.join("status"), contents).unwrap();
        }
    }

    impl Drop for ProcFixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn reads_only_numeric_entries_and_ranks_by_rss_then_pid() {
        let procfs = ProcFixture::new();
        for pid in (20..35).rev() {
            procfs.status(&pid.to_string(), b"Name:\tworker\nVmRSS:\t 50 kB\n");
        }
        procfs.status("42", b"Name:\teditor\nVmRSS:\t4096 kB\n");
        procfs.status("self", b"Name:\tignored\nVmRSS:\t8192 kB\n");
        procfs.status("+50", b"Name:\tignored\nVmRSS:\t8192 kB\n");
        procfs.status("15", b"Name:\tmissing-rss\n");
        fs::create_dir(procfs.0.join("16")).unwrap();
        fs::create_dir_all(procfs.0.join("17/status")).unwrap();

        let rows = read_ranked(&procfs.0, &AtomicBool::new(false)).unwrap();
        assert_eq!(rows.len(), LIMIT);
        assert_eq!(rows[0].rss_bytes, 4 * 1024 * 1024);
        assert_eq!(rows[0].name, "editor");
        assert_eq!(
            rows.iter().map(|row| row.pid).collect::<Vec<_>>(),
            [42, 20, 21, 22, 23, 24, 25, 26, 27, 28]
        );
        assert!(
            read_ranked(&procfs.0, &AtomicBool::new(true))
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            read_ranked(&procfs.0.join("missing"), &AtomicBool::new(false))
                .unwrap_err()
                .kind(),
            io::ErrorKind::NotFound
        );
    }

    #[test]
    fn handles_non_utf8_names_and_validates_rss_units_and_range() {
        let process = parse_status(7, b"VmRSS:\t 12 kB\nName:\ta\xff b\n").unwrap();
        assert_eq!(process.name, "a� b");
        assert_eq!(process.rss_bytes, 12 * 1024);

        for status in [
            "Name:\ta\nVmRSS:\t12 MB\n",
            "Name:\ta\nVmRSS:\t18446744073709551615 kB\n",
            "Name:\ta\nVmRSS:\tbad kB\n",
            "VmRSS:\t12 kB\n",
        ] {
            assert!(parse_status(7, status.as_bytes()).is_none());
        }
    }
}
