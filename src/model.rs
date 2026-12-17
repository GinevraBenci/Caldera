use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

pub struct Entry {
    pub path: PathBuf,
    pub name: String,
    pub key: String,
    pub dir: bool,
    pub hidden: bool,
    pub bytes: u64,
    pub modified: Option<SystemTime>,
}

impl Entry {
    pub fn extension(&self) -> &str {
        if self.dir {
            return "";
        }
        Path::new(&self.key)
            .extension()
            .and_then(|v| v.to_str())
            .unwrap_or("")
    }

    pub fn display(&self, extensions: bool) -> &str {
        if self.dir || extensions {
            return &self.name;
        }
        Path::new(&self.name)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(&self.name)
    }

    pub fn kind(&self) -> String {
        if self.dir {
            return "Folder".into();
        }
        match self.extension() {
            "" => "File".into(),
            ext => format!("{} file", ext.to_uppercase()),
        }
    }

    pub fn date(&self) -> String {
        self.modified
            .and_then(|t| {
                let seconds = match t.duration_since(SystemTime::UNIX_EPOCH) {
                    Ok(d) => i64::try_from(d.as_secs()).ok()?,
                    Err(e) => -i64::try_from(e.duration().as_secs()).ok()?,
                };
                DateTime::from_timestamp(seconds, 0).map(|dt| {
                    dt.with_timezone(&Local)
                        .format("%d %b %Y   %H:%M")
                        .to_string()
                })
            })
            .unwrap_or_else(|| "—".into())
    }
}

pub fn human_size(bytes: u64) -> String {
    let mut n = bytes as f64;
    for unit in ["B", "KB", "MB", "GB", "TB", "PB"] {
        if n < 1024. {
            return if unit == "B" {
                format!("{bytes} B")
            } else {
                format!("{n:.1} {unit}")
            };
        }
        n /= 1024.;
    }
    format!("{n:.1} EB")
}

pub fn title(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

#[derive(Serialize, Deserialize, Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum Column {
    #[default]
    Name,
    Modified,
    Kind,
    Size,
}

#[derive(Serialize, Deserialize, Copy, Clone, Debug, PartialEq, Eq, Default)]
pub struct Sort {
    pub by: Column,
    pub desc: bool,
}

impl Sort {
    pub fn compare(&self, a: &Entry, b: &Entry) -> Ordering {
        b.dir.cmp(&a.dir).then_with(|| {
            let cmp = match self.by {
                Column::Name => a.key.cmp(&b.key),
                Column::Kind => a.extension().cmp(b.extension()),
                Column::Size => a.bytes.cmp(&b.bytes),
                Column::Modified => a.modified.cmp(&b.modified),
            }
            .then_with(|| a.key.cmp(&b.key))
            .then_with(|| a.path.cmp(&b.path));
            if self.desc { cmp.reverse() } else { cmp }
        })
    }
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct Search {
    pub text: String,
    pub types: String,
    pub size: usize,
    pub date: usize,
    pub drive: bool,
    pub exact: bool,
    pub ordered: bool,
}

pub const SIZES: [&str; 5] = [
    "Any size",
    "Under 1 MB",
    "1 – 100 MB",
    "100 MB – 1 GB",
    "1 GB or more",
];
pub const DATES: [&str; 5] = [
    "Any date",
    "Last 24 hours",
    "Last 7 days",
    "Last 30 days",
    "Last year",
];

impl Search {
    pub fn active(&self) -> bool {
        !self.text.trim().is_empty()
            || !self.types.trim().is_empty()
            || self.size != 0
            || self.date != 0
    }
}

pub struct Filter {
    terms: Vec<String>,
    types: Vec<String>,
    cutoff: Option<SystemTime>,
    size: usize,
    exact: bool,
    pub ranked: bool,
    pub sort: Sort,
    pub hidden: bool,
}

impl Filter {
    pub fn new(search: &Search, sort: Sort, hidden: bool) -> Self {
        let terms = search
            .text
            .to_lowercase()
            .split_whitespace()
            .map(str::to_owned)
            .collect::<Vec<_>>();
        let types = search
            .types
            .to_lowercase()
            .split([',', ';', ' '])
            .map(|s| s.trim_start_matches(['*', '.']))
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect();
        let days = match search.date {
            1 => 1,
            2 => 7,
            3 => 30,
            4 => 365,
            _ => 0,
        };
        Self {
            ranked: !terms.is_empty() && !search.ordered,
            terms,
            types,
            exact: search.exact,
            size: search.size,
            sort,
            hidden,
            cutoff: if days == 0 {
                None
            } else {
                SystemTime::now().checked_sub(Duration::from_secs(days * 86400))
            },
        }
    }

    pub fn score(&self, item: &Entry) -> Option<usize> {
        if !self.hidden && item.hidden {
            return None;
        }
        if self.cutoff.is_some() && item.modified < self.cutoff {
            return None;
        }
        if !self.types.is_empty() {
            let ext = item.extension();
            if !self.types.iter().any(|s| {
                if item.dir {
                    s == "folder"
                } else {
                    s == ext || s == "file"
                }
            }) {
                return None;
            }
        }
        let mb = 1024 * 1024;
        if self.size != 0
            && (item.dir
                || !match self.size {
                    1 => item.bytes < mb,
                    2 => (mb..100 * mb).contains(&item.bytes),
                    3 => (100 * mb..1024 * mb).contains(&item.bytes),
                    _ => item.bytes >= 1024 * mb,
                })
        {
            return None;
        }
        let mut score = 0;
        for term in &self.terms {
            score += match item.key.find(term) {
                Some(0) if item.key == *term => 0,
                Some(0) => 1,
                Some(i) => 2 + i,
                None if self.exact => return None,
                None => {
                    let mut haystack = item.key.chars().enumerate();
                    let mut end = 0;
                    for needle in term.chars() {
                        end = haystack.find(|(_, c)| *c == needle)?.0;
                    }
                    65536 + end
                }
            };
        }
        Some(score)
    }
}

pub fn valid_name(input: &str) -> Result<(), String> {
    let stem = input
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_uppercase();
    let reserved = matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || (stem.starts_with("COM") || stem.starts_with("LPT"))
        && stem.chars().count() == 4
        && stem.ends_with(['1', '2', '3', '4', '5', '6', '7', '8', '9', '¹', '²', '³']);
    if input.is_empty()
        || reserved
        || input.ends_with(['.', ' '])
        || input.encode_utf16().count() > 255
        || input.chars().any(|c| c < ' ' || "<>:\"/\\|?*".contains(c))
    {
        Err("Enter a valid Windows name without a path, reserved characters or a trailing space or dot.".into())
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Entry {
        Entry {
            path: "holiday photo.PNG".into(),
            name: "holiday photo.PNG".into(),
            key: "holiday photo.png".into(),
            dir: false,
            hidden: true,
            bytes: 1024 * 1024,
            modified: Some(SystemTime::now()),
        }
    }

    #[test]
    fn filters_combine() {
        let q = Search {
            text: "Hly pHo".into(),
            types: "txt, .PNG".into(),
            size: 2,
            date: 1,
            ..Search::default()
        };
        let score = |q: &Search, hidden| Filter::new(q, Sort::default(), hidden).score(&sample());
        assert!(score(&q, true).is_some());
        assert!(score(&q, false).is_none());
        assert!(
            score(
                &Search {
                    size: 1,
                    ..q.clone()
                },
                true
            )
            .is_none()
        );
        assert!(
            score(
                &Search {
                    exact: true,
                    ..q.clone()
                },
                true
            )
            .is_none()
        );
        assert!(
            score(
                &Search {
                    types: "jpeg".into(),
                    ..q
                },
                true
            )
            .is_none()
        );
    }

    #[test]
    fn names_and_extensions() {
        assert_eq!(sample().display(false), "holiday photo");
        assert_eq!(sample().display(true), "holiday photo.PNG");
        for s in [
            "..",
            "Nul.txt",
            " \\",
            "COM3",
            "name.",
            "D:folder",
            "child/file",
            "",
        ] {
            assert!(valid_name(s).is_err());
        }
        for s in ["file.png", ".env", "文件", "Photos 2026"] {
            assert!(valid_name(s).is_ok());
        }
    }
}
