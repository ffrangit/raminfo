use std::{
    io,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender, TryRecvError},
    },
    thread,
    time::{Duration, Instant},
};

use super::processes::Process;

const SCAN_INTERVAL: Duration = Duration::from_secs(2);

pub(super) type ReadProcesses = Arc<dyn Fn(&AtomicBool) -> io::Result<Vec<Process>> + Send + Sync>;

struct Snapshot {
    started_at: Instant,
    rows: Vec<Process>,
}

#[derive(Default)]
pub(super) struct Ranking {
    next_scan: Option<Instant>,
    worker: Option<Worker>,
    snapshot: Option<Snapshot>,
    failed: bool,
}

pub(super) enum RankingView<'a> {
    Loading,
    Unavailable,
    Results {
        rows: &'a [Process],
        age: Duration,
        stale: bool,
    },
}

impl Ranking {
    pub(super) fn toggle(&mut self, now: Instant) {
        if self.next_scan.take().is_some() {
            if let Some(worker) = &self.worker {
                worker.cancel();
            }
            return;
        }

        self.next_scan = Some(now);
        self.snapshot = None;
        self.failed = false;
    }

    pub(super) fn refresh(&mut self, now: Instant, scan: &ReadProcesses) -> bool {
        let mut changed = false;
        if let Some(result) = self.worker.as_mut().and_then(Worker::poll) {
            self.failed = result.is_err();
            if let Ok(snapshot) = result {
                self.snapshot = Some(snapshot);
            }
            changed = true;
        }

        if self.next_scan.is_some_and(|next| now >= next)
            && self
                .worker
                .as_ref()
                .is_none_or(|worker| worker.pending.is_none())
        {
            self.next_scan = Some(now + SCAN_INTERVAL);
            if self.worker.is_none() {
                self.worker = Worker::start(Arc::clone(scan)).ok();
            }
            if !self.worker.as_mut().is_some_and(Worker::request) {
                self.worker = None;
                self.failed = true;
                changed = true;
            }
        }
        changed
    }

    pub(super) fn view(&self, now: Instant) -> Option<RankingView<'_>> {
        self.next_scan?;
        Some(match &self.snapshot {
            Some(snapshot) => {
                let age = now.saturating_duration_since(snapshot.started_at);
                RankingView::Results {
                    rows: &snapshot.rows,
                    age,
                    stale: self.failed || age >= 2 * SCAN_INTERVAL,
                }
            }
            None if self.failed => RankingView::Unavailable,
            None => RankingView::Loading,
        })
    }
}

struct Worker {
    requests: Sender<Arc<AtomicBool>>,
    results: Receiver<io::Result<Snapshot>>,
    pending: Option<Arc<AtomicBool>>,
}

impl Worker {
    fn start(scan: ReadProcesses) -> io::Result<Self> {
        let (requests, inbox) = mpsc::channel::<Arc<AtomicBool>>();
        let (outbox, results) = mpsc::channel();
        thread::Builder::new()
            .name("raminfo-processes".to_owned())
            .spawn(move || {
                while let Ok(cancelled) = inbox.recv() {
                    let started_at = Instant::now();
                    let result = if cancelled.load(Ordering::Relaxed) {
                        Ok(Vec::new())
                    } else {
                        scan(&cancelled)
                    };
                    if outbox
                        .send(result.map(|rows| Snapshot { started_at, rows }))
                        .is_err()
                    {
                        break;
                    }
                }
            })?;
        Ok(Self {
            requests,
            results,
            pending: None,
        })
    }

    fn request(&mut self) -> bool {
        let cancelled = Arc::new(AtomicBool::new(false));
        if self.requests.send(Arc::clone(&cancelled)).is_err() {
            return false;
        }
        self.pending = Some(cancelled);
        true
    }

    fn poll(&mut self) -> Option<io::Result<Snapshot>> {
        let cancelled = self.pending.as_ref()?;
        let result = match self.results.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "process scanner stopped",
            )),
        };
        let ignore = cancelled.load(Ordering::Relaxed);
        self.pending = None;
        (!ignore).then_some(result)
    }

    fn cancel(&self) {
        if let Some(cancelled) = &self.pending {
            cancelled.store(true, Ordering::Relaxed);
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        // Do not wait for a procfs read before restoring the terminal.
        self.cancel();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn failed_refresh_keeps_the_last_snapshot_and_marks_it_stale() {
        let now = Instant::now();
        let (requests, _inbox) = mpsc::channel();
        let (outbox, results) = mpsc::channel();
        let mut ranking = Ranking {
            next_scan: Some(now + SCAN_INTERVAL),
            worker: Some(Worker {
                requests,
                results,
                pending: Some(Arc::new(AtomicBool::new(false))),
            }),
            snapshot: Some(Snapshot {
                started_at: now,
                rows: vec![Process {
                    pid: 12,
                    name: "editor".to_owned(),
                    rss_bytes: 64 * 1024 * 1024,
                }],
            }),
            failed: false,
        };
        let scan: ReadProcesses = Arc::new(|_| panic!("no scan is due"));
        assert!(matches!(
            ranking.view(now + 2 * SCAN_INTERVAL),
            Some(RankingView::Results { stale: true, .. })
        ));

        outbox
            .send(Err(io::ErrorKind::PermissionDenied.into()))
            .unwrap();
        assert!(ranking.refresh(now + Duration::from_secs(1), &scan));
        assert!(matches!(
            ranking.view(now + Duration::from_secs(1)),
            Some(RankingView::Results { rows, stale: true, .. }) if rows[0].pid == 12
        ));
    }

    #[test]
    fn hidden_ranking_cancels_and_reopens_without_overlapping_scans() {
        let mut ranking = Ranking::default();
        let (started, starts) = mpsc::channel();
        let (resume, resumes) = mpsc::channel();
        let resumes = Mutex::new(resumes);
        let scan: ReadProcesses = Arc::new(move |cancelled| {
            started.send(()).unwrap();
            resumes
                .lock()
                .unwrap()
                .recv_timeout(Duration::from_secs(3))
                .unwrap();
            Ok(vec![Process {
                pid: 1,
                name: if cancelled.load(Ordering::Relaxed) {
                    "cancelled"
                } else {
                    "current"
                }
                .to_owned(),
                rss_bytes: 1024,
            }])
        });
        let now = Instant::now();
        let later = now + 3 * SCAN_INTERVAL;
        let timeout = Duration::from_secs(2);

        assert!(!ranking.refresh(now, &scan));
        assert!(ranking.worker.is_none());
        ranking.toggle(now);
        assert!(matches!(ranking.view(now), Some(RankingView::Loading)));
        ranking.refresh(now, &scan);
        starts.recv_timeout(timeout).unwrap();

        ranking.toggle(later);
        assert!(ranking.view(later).is_none());
        ranking.toggle(later);
        assert!(!ranking.refresh(later, &scan));
        assert!(matches!(starts.try_recv(), Err(TryRecvError::Empty)));
        resume.send(()).unwrap();

        let deadline = Instant::now() + timeout;
        while starts.try_recv().is_err() {
            assert!(Instant::now() < deadline, "replacement scan did not start");
            ranking.refresh(later, &scan);
            thread::sleep(Duration::from_millis(1));
        }
        assert!(matches!(ranking.view(later), Some(RankingView::Loading)));
        resume.send(()).unwrap();

        while !ranking.refresh(later, &scan) {
            assert!(Instant::now() < deadline, "replacement scan did not finish");
            thread::sleep(Duration::from_millis(1));
        }
        assert!(matches!(
            ranking.view(Instant::now()),
            Some(RankingView::Results { rows, stale: false, .. }) if rows[0].name == "current"
        ));
    }
}
