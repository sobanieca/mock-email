//! The messages, one `<id>.eml` file each in `~/.mock-email/emails`, exactly
//! as they arrived. The id is the time of arrival in milliseconds and a
//! counter, so the names sort from the oldest to the newest. Only the newest
//! `KEEP` messages stay: a new one removes the oldest past that.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};

const EXTENSION: &str = ".eml";

/// How many messages stay. There is no option: the folder never needs a
/// cleanup.
pub const KEEP: usize = 100;

pub struct Mailbox {
    dir: PathBuf,
    keep: usize,
    writes: Mutex<()>,
    counter: AtomicU32,
}

static MAILBOX: OnceLock<Mailbox> = OnceLock::new();

pub fn init(dir: PathBuf) {
    let _ = MAILBOX.set(Mailbox::new(dir, KEEP));
}

pub fn get() -> &'static Mailbox {
    MAILBOX.get().expect("mailbox::init was not called")
}

/// An id is digits and dashes only, so it never names a path outside the
/// folder.
pub fn is_id(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit() || byte == b'-')
}

/// The time of arrival of a message, in milliseconds since the epoch.
pub fn received_millis(id: &str) -> u64 {
    id.split('-')
        .next()
        .and_then(|millis| millis.parse().ok())
        .unwrap_or(0)
}

impl Mailbox {
    pub fn new(dir: PathBuf, keep: usize) -> Mailbox {
        Mailbox {
            dir,
            keep: keep.max(1),
            writes: Mutex::new(()),
            counter: AtomicU32::new(0),
        }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn keep(&self) -> usize {
        self.keep
    }

    fn path(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}{EXTENSION}"))
    }

    /// Stores a message and removes the oldest past `keep`. Answers its id.
    pub fn save(&self, raw: &[u8]) -> io::Result<String> {
        let _guard = self.writes.lock().unwrap_or_else(|err| err.into_inner());
        fs::create_dir_all(&self.dir)?;
        let millis = crate::time::now_millis();
        let id = loop {
            let count = self.counter.fetch_add(1, Ordering::Relaxed) % 10_000;
            let id = format!("{millis:013}-{count:04}");
            if !self.path(&id).exists() {
                break id;
            }
        };
        let partial = self.dir.join(format!(".{id}.partial"));
        let mut file = fs::File::create(&partial)?;
        file.write_all(raw)?;
        file.sync_all()?;
        fs::rename(&partial, self.path(&id))?;
        let ids = self.ids();
        for old in ids.iter().skip(self.keep) {
            let _ = fs::remove_file(self.path(old));
        }
        Ok(id)
    }

    /// The ids of the messages, the newest first.
    pub fn ids(&self) -> Vec<String> {
        let Ok(entries) = fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        let mut ids: Vec<String> = entries
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().into_string().ok()?;
                let id = name.strip_suffix(EXTENSION)?;
                is_id(id).then(|| id.to_string())
            })
            .collect();
        ids.sort_unstable_by(|a, b| b.cmp(a));
        ids
    }

    /// The id of a message: `latest` is the newest one.
    fn resolve(&self, id: &str) -> Option<String> {
        match id {
            "latest" => self.ids().into_iter().next(),
            id if is_id(id) => Some(id.to_string()),
            _ => None,
        }
    }

    /// The raw message. `latest` is the newest one.
    pub fn read(&self, id: &str) -> Option<(String, Vec<u8>)> {
        let id = self.resolve(id)?;
        let raw = fs::read(self.path(&id)).ok()?;
        Some((id, raw))
    }

    /// Removes a message (`latest` is the newest one). Answers its id.
    pub fn delete(&self, id: &str) -> Option<String> {
        let id = self.resolve(id)?;
        fs::remove_file(self.path(&id)).ok()?;
        Some(id)
    }

    /// Removes every message. Answers how many there were.
    pub fn clear(&self) -> usize {
        let _guard = self.writes.lock().unwrap_or_else(|err| err.into_inner());
        self.ids()
            .iter()
            .filter(|id| fs::remove_file(self.path(id)).is_ok())
            .count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_mailbox(name: &str, keep: usize) -> Mailbox {
        let dir =
            std::env::temp_dir().join(format!("mock-email-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        Mailbox::new(dir, keep)
    }

    #[test]
    fn keeps_only_the_newest_messages() {
        let mailbox = temp_mailbox("rotation", 3);
        let ids: Vec<String> = (0..5)
            .map(|index| mailbox.save(format!("Subject: {index}\r\n\r\n").as_bytes()))
            .collect::<Result<_, _>>()
            .unwrap();
        let kept = mailbox.ids();
        assert_eq!(kept, [ids[4].clone(), ids[3].clone(), ids[2].clone()]);
        assert_eq!(mailbox.read("latest").unwrap().1, b"Subject: 4\r\n\r\n");
        assert!(mailbox.read(&ids[0]).is_none());
        assert_eq!(mailbox.delete(&ids[3]), Some(ids[3].clone()));
        assert_eq!(mailbox.delete(&ids[3]), None);
        assert_eq!(mailbox.delete("latest"), Some(ids[4].clone()));
        assert_eq!(mailbox.ids().len(), 1);
        assert_eq!(mailbox.clear(), 1);
        assert!(mailbox.ids().is_empty());
        let _ = fs::remove_dir_all(mailbox.dir());
    }

    #[test]
    fn refuses_ids_that_are_not_names_of_messages() {
        let mailbox = temp_mailbox("ids", 3);
        assert!(mailbox.read("../secret").is_none());
        assert!(mailbox.delete("../secret").is_none());
        assert!(is_id("1765450000123-0001"));
        assert!(!is_id("a/b"));
        assert_eq!(received_millis("1765450000123-0001"), 1_765_450_000_123);
    }
}
