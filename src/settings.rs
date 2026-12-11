//! Where mock-email keeps its files: `~/.mock-email`, with the messages in
//! `~/.mock-email/emails`.

use std::path::{Path, PathBuf};

pub fn data_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .filter(|home| !home.is_empty())
        .map(|home| PathBuf::from(home).join(".mock-email"))
}

pub fn emails_dir() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join("emails"))
}

/// The folder of `~/.mock-email` where the install script puts the binary.
/// `reset` leaves it.
const BIN: &str = "bin";

/// `mock-email reset`: removes everything mock-email keeps in `dir` (the
/// emails and the cache of the update check), but the installed binary.
fn reset_dir(dir: &Path) -> Result<String, String> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return Ok(format!(
                "Nothing to remove: {} does not exist",
                dir.display()
            ));
        }
        Err(err) => return Err(format!("Failed to read {}: {err}", dir.display())),
    };
    let mut kept_bin = false;
    for entry in entries.flatten() {
        if entry.file_name() == BIN {
            kept_bin = true;
            continue;
        }
        let path = entry.path();
        let removed = if path.is_dir() {
            std::fs::remove_dir_all(&path)
        } else {
            std::fs::remove_file(&path)
        };
        removed.map_err(|err| format!("Failed to remove {}: {err}", path.display()))?;
    }
    if kept_bin {
        Ok(format!(
            "Removed the emails and settings in {} (kept the mock-email binary in {BIN}/)",
            dir.display()
        ))
    } else {
        let _ = std::fs::remove_dir(dir);
        Ok(format!("Removed {}", dir.display()))
    }
}

pub fn reset() -> Result<String, String> {
    reset_dir(&data_dir().ok_or("HOME is not set")?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reset_keeps_the_installed_binary() {
        let dir = std::env::temp_dir().join(format!("mock-email-reset-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("emails")).unwrap();
        std::fs::create_dir_all(dir.join(BIN)).unwrap();
        std::fs::write(dir.join("emails/1-0000.eml"), "x").unwrap();
        std::fs::write(dir.join("latest-version"), "1\n0.1.0\n").unwrap();
        std::fs::write(dir.join(BIN).join("mock-email"), "binary").unwrap();
        assert!(
            reset_dir(&dir)
                .unwrap()
                .contains("kept the mock-email binary")
        );
        assert!(dir.join(BIN).join("mock-email").exists());
        assert!(!dir.join("emails").exists());
        assert!(!dir.join("latest-version").exists());
        std::fs::remove_dir_all(dir.join(BIN)).unwrap();
        assert!(reset_dir(&dir).unwrap().starts_with("Removed "));
        assert!(!dir.exists());
        assert!(reset_dir(&dir).unwrap().starts_with("Nothing to remove"));
    }
}
