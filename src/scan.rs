use crate::model::{Entry, Filter};
use eframe::egui::Context;
use std::fs;
use std::os::windows::fs::MetadataExt;
use std::path::PathBuf;
use std::sync::{
    Arc, Mutex,
    mpsc::{self, Receiver, Sender, TryRecvError},
};
use std::time::{Duration, Instant};
use windows::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_REPARSE_POINT,
};

#[derive(Default)]
pub struct Snapshot {
    pub rows: Vec<Arc<Entry>>,
    pub scanned: usize,
    pub skipped: usize,
    pub error: Option<String>,
    pub done: bool,
    version: u64,
}

type Slot = Arc<Mutex<Option<Snapshot>>>;

pub struct Scan {
    pub root: PathBuf,
    pub recursive: bool,
    changes: Sender<(u64, Filter)>,
    results: Slot,
    version: u64,
}

impl Scan {
    pub fn start(
        ctx: Context,
        root: PathBuf,
        recursive: bool,
        filter: Filter,
    ) -> Result<Self, String> {
        let (changes, rx) = mpsc::channel();
        let results = Slot::default();
        let mut worker = Worker {
            ctx,
            rx,
            results: results.clone(),
            version: 0,
            filter,
            cache: Vec::new(),
            hits: Vec::new(),
            skipped: 0,
            error: None,
            last: Instant::now(),
        };
        let path = root.clone();
        std::thread::Builder::new()
            .name("enumerate".into())
            .spawn(move || worker.walk(path, recursive))
            .map_err(|e| e.to_string())?;
        Ok(Self {
            root,
            recursive,
            changes,
            results,
            version: 0,
        })
    }

    pub fn update(&mut self, filter: Filter) -> bool {
        self.version = self.version.wrapping_add(1);
        self.changes.send((self.version, filter)).is_ok()
    }

    pub fn take(&self) -> Option<Snapshot> {
        self.results
            .try_lock()
            .ok()?
            .take()
            .filter(|s| s.version == self.version)
    }
}

struct Worker {
    ctx: Context,
    rx: Receiver<(u64, Filter)>,
    results: Slot,
    version: u64,
    filter: Filter,
    cache: Vec<Arc<Entry>>,
    hits: Vec<(usize, usize)>,
    skipped: usize,
    error: Option<String>,
    last: Instant,
}

impl Worker {
    fn publish(&mut self, done: bool) {
        let entries = &self.cache;
        let f = &self.filter;
        self.hits.sort_unstable_by(|&(sa, a), &(sb, b)| {
            let cmp = if f.ranked {
                sa.cmp(&sb)
            } else {
                std::cmp::Ordering::Equal
            };
            cmp.then_with(|| f.sort.compare(&entries[a], &entries[b]))
        });
        let rows = self.hits.iter().map(|&(_, i)| entries[i].clone()).collect();
        let snap = Snapshot {
            rows,
            scanned: entries.len(),
            skipped: self.skipped,
            error: self.error.clone(),
            done,
            version: self.version,
        };
        if let Ok(mut slot) = self.results.lock() {
            let previous = slot.replace(snap);
            drop(slot);
            drop(previous);
        }
        self.ctx.request_repaint();
        self.last = Instant::now();
    }

    fn changes(&mut self, done: bool, mut incoming: Option<(u64, Filter)>) -> bool {
        loop {
            loop {
                match self.rx.try_recv() {
                    Ok(q) => incoming = Some(q),
                    Err(TryRecvError::Disconnected) => return false,
                    Err(TryRecvError::Empty) => break,
                }
            }
            let Some((version, filter)) = incoming.take() else {
                return true;
            };
            self.version = version;
            self.filter = filter;
            self.hits.clear();
            for (i, e) in self.cache.iter().enumerate() {
                if i % 2048 == 0 {
                    match self.rx.try_recv() {
                        Ok(q) => {
                            incoming = Some(q);
                            break;
                        }
                        Err(TryRecvError::Disconnected) => return false,
                        Err(TryRecvError::Empty) => {}
                    }
                }
                if let Some(score) = self.filter.score(e) {
                    self.hits.push((score, i));
                }
            }
            if incoming.is_none() {
                self.publish(done);
                return true;
            }
        }
    }

    fn tick(&mut self) -> bool {
        if !self.changes(false, None) {
            return false;
        }
        let ms = match self.hits.len() {
            0..=9999 => 90,
            10000..=99999 => 200,
            _ => 600,
        };
        if self.last.elapsed() >= Duration::from_millis(ms) {
            self.publish(false);
        }
        true
    }

    fn walk(&mut self, root: PathBuf, recursive: bool) {
        let stamp = || fs::metadata(&root).and_then(|m| m.modified()).ok();
        loop {
            let initial = stamp();
            self.enumerate(&root, recursive);
            if !self.changes(false, None) {
                return;
            }
            self.publish(true);
            loop {
                let query = if recursive {
                    match self.rx.recv() {
                        Ok(q) => q,
                        Err(_) => return,
                    }
                } else {
                    match self.rx.recv_timeout(Duration::from_millis(1500)) {
                        Ok(q) => q,
                        Err(mpsc::RecvTimeoutError::Disconnected) => return,
                        Err(mpsc::RecvTimeoutError::Timeout) if stamp() != initial => break,
                        Err(mpsc::RecvTimeoutError::Timeout) => continue,
                    }
                };
                if !self.changes(true, Some(query)) {
                    return;
                }
            }
            self.cache.clear();
            self.hits.clear();
            self.skipped = 0;
            self.error = None;
            self.last = Instant::now();
        }
    }

    fn enumerate(&mut self, root: &std::path::Path, recursive: bool) {
        let mut pending = vec![root.to_owned()];
        while let Some(path) = pending.pop() {
            if !self.tick() {
                return;
            }
            let files = match fs::read_dir(&path) {
                Ok(files) => files,
                Err(e) => {
                    self.skipped += 1;
                    if path == root {
                        self.error = Some(format!("Cannot read {} · {e}", path.display()));
                    }
                    continue;
                }
            };
            for (n, item) in files.enumerate() {
                if n % 128 == 0 && !self.tick() {
                    return;
                }
                let Ok(file) = item else {
                    self.skipped += 1;
                    continue;
                };
                let Ok(meta) = file.metadata() else {
                    self.skipped += 1;
                    continue;
                };
                let hidden = meta.file_attributes() & FILE_ATTRIBUTE_HIDDEN.0 != 0;
                let link = meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0;
                let dir = meta.file_attributes() & FILE_ATTRIBUTE_DIRECTORY.0 != 0;
                let path = file.path();
                if dir && recursive && (!hidden || self.filter.hidden) {
                    if link {
                        self.skipped += 1;
                    } else {
                        pending.push(path.clone());
                    }
                }
                let name = file.file_name().to_string_lossy().into_owned();
                let entry = Entry {
                    path,
                    key: name.to_lowercase(),
                    name,
                    dir,
                    hidden,
                    bytes: meta.len(),
                    modified: meta.modified().ok(),
                };
                if let Some(score) = self.filter.score(&entry) {
                    self.hits.push((score, self.cache.len()));
                }
                self.cache.push(Arc::new(entry));
                if self.cache.len() == 96 {
                    self.publish(false);
                }
            }
            if path == root && !pending.is_empty() {
                self.publish(false);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Search, Sort};
    fn finish(s: &Scan) -> Snapshot {
        let now = Instant::now();
        loop {
            if let Some(v) = s.take().filter(|v| v.done) {
                return v;
            }
            assert!(now.elapsed() < Duration::from_secs(45));
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    #[test]
    fn recursive_and_live_refilter() -> Result<(), String> {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
        let f = |text: &str| {
            Filter::new(
                &Search {
                    text: text.into(),
                    ..Search::default()
                },
                Sort::default(),
                true,
            )
        };
        let mut s = Scan::start(Context::default(), root, true, f("scan.rs"))?;
        assert!(finish(&s).rows.iter().any(|e| e.name == "scan.rs"));
        s.update(f("nonexistentquery"));
        s.update(f("model.rs"));
        assert_eq!(finish(&s).rows[0].name, "model.rs");
        Ok(())
    }

    #[test]
    #[ignore]
    fn large_directory() -> Result<(), String> {
        let root = PathBuf::from(std::env::var_os("CALDERA_BENCH").ok_or("Set CALDERA_BENCH")?);
        let t = Instant::now();
        let f = |text: &str| {
            Filter::new(
                &Search {
                    text: text.into(),
                    exact: true,
                    ..Search::default()
                },
                Sort::default(),
                true,
            )
        };
        let mut s = Scan::start(Context::default(), root, false, f(""))?;
        let snap = finish(&s);
        assert!(snap.rows.len() >= 100000);
        println!("{} entries in {:?}", snap.rows.len(), t.elapsed());
        let t = Instant::now();
        s.update(f("099999.txt"));
        assert_eq!(finish(&s).rows.len(), 1);
        println!("Refilter in {:?}", t.elapsed());
        Ok(())
    }

    #[test]
    fn long_path_hidden_files_and_external_changes() -> Result<(), Box<dyn std::error::Error>> {
        use std::os::windows::fs::OpenOptionsExt;
        let base = std::env::temp_dir().join(format!("caldera-scan-{}", std::process::id()));
        let nested = base.join("a".repeat(145)).join("b".repeat(145));
        fs::create_dir(&base)?;
        fs::create_dir_all(&nested)?;
        let hidden = nested.join("private.txt");
        let normal = nested.join("visible.txt");
        fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .attributes(FILE_ATTRIBUTE_HIDDEN.0)
            .open(&hidden)?;
        let filter = |show| Filter::new(&Search::default(), Sort::default(), show);
        let mut scan = Scan::start(Context::default(), nested.clone(), false, filter(false))?;
        assert!(finish(&scan).rows.is_empty());
        scan.update(filter(true));
        assert_eq!(finish(&scan).rows[0].path, hidden);
        fs::write(&normal, "sample")?;
        assert_eq!(finish(&scan).rows.len(), 2);
        drop(scan);
        fs::remove_file(normal)?;
        fs::remove_file(hidden)?;
        fs::remove_dir(&nested)?;
        fs::remove_dir(base.join("a".repeat(145)))?;
        fs::remove_dir(&base)?;
        let missing = Scan::start(Context::default(), base, true, filter(true))?;
        assert!(finish(&missing).error.is_some());
        Ok(())
    }
}
