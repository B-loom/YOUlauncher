//! Download and install jobs: live progress for the Downloads page, cancellation, a history kept
//! on disk, and the list of installs interrupted by closing the launcher so they can resume.
//!
//! Resuming is real and cheap: the download engine only writes a file at its final path after
//! its hash matched, so a restarted install skips every file that is already whole.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use serde::{Deserialize, Serialize};

use crate::util;

/// The error a cancelled job ends with.
#[derive(Debug)]
pub struct Cancelled;

impl std::fmt::Display for Cancelled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Annulé")
    }
}
impl std::error::Error for Cancelled {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobState {
    Running,
    Done,
    Failed(String),
    Cancelled,
}

/// What an interrupted job needs to start again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Resume {
    /// Install everything an instance needs (game, loader, Java, or Horizon's resources).
    Instance { id: String },
}

pub struct Job {
    pub id: u64,
    pub title: String,
    pub resume: Option<Resume>,
    pub started_at: i64,
    started: Instant,
    pub bytes_done: AtomicU64,
    pub bytes_total: AtomicU64,
    pub files_done: AtomicU64,
    pub files_total: AtomicU64,
    /// Bytes per second over the last second.
    pub speed: AtomicU64,
    cancel: AtomicBool,
    state: Mutex<JobState>,
    stage: Mutex<String>,
    elapsed_at_end: Mutex<Option<f32>>,
    sample: Mutex<(Instant, u64)>,
    /// Progress reported by a tool (millionths, or `u32::MAX` when unset).
    manual: std::sync::atomic::AtomicU32,
}

impl Job {
    /// Progress from a tool that reports its own fraction (horizon-prepare).
    pub fn set_fraction(&self, f: f32) {
        self.manual.store((f.clamp(0.0, 1.0) * 1_000_000.0) as u32, Ordering::Relaxed);
    }
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
    pub fn is_cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
    /// `Err(Cancelled)` once the user asked to stop.
    pub fn check(&self) -> anyhow::Result<()> {
        if self.is_cancelled() {
            Err(Cancelled.into())
        } else {
            Ok(())
        }
    }
    pub fn set_stage(&self, stage: impl Into<String>) {
        *self.stage.lock().expect("stage lock") = stage.into();
    }
    pub fn stage(&self) -> String {
        self.stage.lock().expect("stage lock").clone()
    }
    pub fn state(&self) -> JobState {
        self.state.lock().expect("state lock").clone()
    }
    pub fn is_running(&self) -> bool {
        self.state() == JobState::Running
    }
    pub fn add_total(&self, files: u64, bytes: u64) {
        self.files_total.fetch_add(files, Ordering::Relaxed);
        self.bytes_total.fetch_add(bytes, Ordering::Relaxed);
    }
    /// Counts received bytes and refreshes the speed about once a second.
    pub fn add_bytes(&self, n: u64) {
        let done = self.bytes_done.fetch_add(n, Ordering::Relaxed) + n;
        let mut sample = self.sample.lock().expect("sample lock");
        let elapsed = sample.0.elapsed().as_secs_f32();
        if elapsed >= 1.0 {
            let speed = (done.saturating_sub(sample.1)) as f32 / elapsed;
            self.speed.store(speed as u64, Ordering::Relaxed);
            *sample = (Instant::now(), done);
        }
    }
    /// Takes back bytes of a download that failed and will be retried.
    pub fn remove_bytes(&self, n: u64) {
        self.bytes_done.fetch_sub(n.min(self.bytes_done.load(Ordering::Relaxed)), Ordering::Relaxed);
    }
    pub fn elapsed_secs(&self) -> f32 {
        self.elapsed_at_end
            .lock()
            .expect("elapsed lock")
            .unwrap_or_else(|| self.started.elapsed().as_secs_f32())
    }
    /// Fraction done in 0..=1, by bytes when sizes are known, else by files.
    pub fn fraction(&self) -> f32 {
        let manual = self.manual.load(Ordering::Relaxed);
        if manual != u32::MAX {
            return manual as f32 / 1_000_000.0;
        }
        let total = self.bytes_total.load(Ordering::Relaxed);
        if total > 0 {
            return (self.bytes_done.load(Ordering::Relaxed) as f32 / total as f32).min(1.0);
        }
        let files = self.files_total.load(Ordering::Relaxed);
        if files > 0 {
            return (self.files_done.load(Ordering::Relaxed) as f32 / files as f32).min(1.0);
        }
        0.0
    }
    /// Seconds left at the current speed, when it can be estimated.
    pub fn eta_secs(&self) -> Option<u64> {
        let speed = self.speed.load(Ordering::Relaxed);
        let total = self.bytes_total.load(Ordering::Relaxed);
        let done = self.bytes_done.load(Ordering::Relaxed);
        (speed > 0 && total > done).then(|| (total - done) / speed)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub title: String,
    pub started_at: i64,
    pub finished_at: i64,
    pub bytes: u64,
    pub files: u64,
    /// "ok", "cancelled", or the error message.
    pub result: String,
}

#[derive(Default, Serialize, Deserialize)]
struct HistoryFile {
    entries: Vec<HistoryEntry>,
    #[serde(default)]
    pending: Vec<Resume>,
}

pub struct Jobs {
    list: Mutex<Vec<Arc<Job>>>,
    next: AtomicU64,
    path: PathBuf,
    file: Mutex<HistoryFile>,
}

const HISTORY_LEN: usize = 100;

impl Jobs {
    pub fn new(path: PathBuf) -> Jobs {
        let file = util::read_json(&path).ok().flatten().unwrap_or_default();
        Jobs { list: Mutex::new(Vec::new()), next: AtomicU64::new(1), path, file: Mutex::new(file) }
    }

    pub fn start(&self, title: impl Into<String>, resume: Option<Resume>) -> Arc<Job> {
        let job = Arc::new(Job {
            id: self.next.fetch_add(1, Ordering::Relaxed),
            title: title.into(),
            resume: resume.clone(),
            started_at: util::now_unix(),
            started: Instant::now(),
            bytes_done: AtomicU64::new(0),
            bytes_total: AtomicU64::new(0),
            files_done: AtomicU64::new(0),
            files_total: AtomicU64::new(0),
            speed: AtomicU64::new(0),
            cancel: AtomicBool::new(false),
            state: Mutex::new(JobState::Running),
            stage: Mutex::new("Préparation…".into()),
            elapsed_at_end: Mutex::new(None),
            sample: Mutex::new((Instant::now(), 0)),
            manual: std::sync::atomic::AtomicU32::new(u32::MAX),
        });
        self.list.lock().expect("jobs lock").push(job.clone());
        if let Some(r) = resume {
            let mut file = self.file.lock().expect("history lock");
            if !file.pending.contains(&r) {
                file.pending.push(r);
                self.save(&file);
            }
        }
        job
    }

    /// Records how a job ended. A cancelled or failed resumable job stays pending.
    pub fn finish<T>(&self, job: &Job, result: &anyhow::Result<T>) {
        let state = match result {
            Ok(_) => JobState::Done,
            Err(e) if e.downcast_ref::<Cancelled>().is_some() => JobState::Cancelled,
            Err(e) => JobState::Failed(format!("{e:#}")),
        };
        *job.elapsed_at_end.lock().expect("elapsed lock") = Some(job.started.elapsed().as_secs_f32());
        job.speed.store(0, Ordering::Relaxed);
        job.set_stage(match &state {
            JobState::Done => "Terminé".to_string(),
            JobState::Cancelled => "Annulé".to_string(),
            JobState::Failed(e) => format!("Échec : {e}"),
            JobState::Running => unreachable!(),
        });
        let entry = HistoryEntry {
            title: job.title.clone(),
            started_at: job.started_at,
            finished_at: util::now_unix(),
            bytes: job.bytes_done.load(Ordering::Relaxed),
            files: job.files_done.load(Ordering::Relaxed),
            result: match &state {
                JobState::Done => "ok".into(),
                JobState::Cancelled => "cancelled".into(),
                JobState::Failed(e) => e.clone(),
                JobState::Running => unreachable!(),
            },
        };
        let mut file = self.file.lock().expect("history lock");
        if state == JobState::Done {
            if let Some(r) = &job.resume {
                file.pending.retain(|p| p != r);
            }
        }
        file.entries.insert(0, entry);
        file.entries.truncate(HISTORY_LEN);
        self.save(&file);
        *job.state.lock().expect("state lock") = state;
    }

    pub fn all(&self) -> Vec<Arc<Job>> {
        self.list.lock().expect("jobs lock").clone()
    }

    pub fn running(&self) -> Vec<Arc<Job>> {
        self.all().into_iter().filter(|j| j.is_running()).collect()
    }

    /// Whether a running job already works on this resumable target.
    pub fn is_busy(&self, resume: &Resume) -> bool {
        self.running().iter().any(|j| j.resume.as_ref() == Some(resume))
    }

    /// Removes ended jobs from the live list (they stay in the history).
    pub fn clear_finished(&self) {
        self.list.lock().expect("jobs lock").retain(|j| j.is_running());
    }

    pub fn history(&self) -> Vec<HistoryEntry> {
        self.file.lock().expect("history lock").entries.clone()
    }

    pub fn clear_history(&self) {
        let mut file = self.file.lock().expect("history lock");
        file.entries.clear();
        self.save(&file);
    }

    /// Installs that did not finish, minus those running now.
    pub fn pending(&self) -> Vec<Resume> {
        let pending = self.file.lock().expect("history lock").pending.clone();
        pending.into_iter().filter(|r| !self.is_busy(r)).collect()
    }

    pub fn forget_pending(&self, resume: &Resume) {
        let mut file = self.file.lock().expect("history lock");
        file.pending.retain(|p| p != resume);
        self.save(&file);
    }

    fn save(&self, file: &HistoryFile) {
        if let Err(e) = util::write_json(&self.path, file) {
            eprintln!("YOUlauncher: historique non enregistré : {e:#}");
        }
    }
}
