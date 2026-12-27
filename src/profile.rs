//! The folder WebView2 works in during a private session.
//!
//! WebView2 always needs one and by default creates `tesla_auth.exe.WebView2`
//! next to the executable, private session or not, and leaves it there. Private
//! sessions get a folder of their own under the user's temporary files instead,
//! which is deleted when the app closes.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const PREFIX: &str = "tesla_auth-private-";
/// Held while the folder is in use. The system releases it when the process
/// ends, however it ends.
const LOCK: &str = "lock";
const DATA: &str = "data";

pub struct PrivateProfile {
    root: PathBuf,
    lock: File,
}

impl PrivateProfile {
    pub fn new() -> io::Result<Self> {
        let parent = std::env::temp_dir();
        remove_abandoned(&parent);
        Self::create_in(&parent)
    }

    fn create_in(parent: &Path) -> io::Result<Self> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        let root = parent.join(format!("{PREFIX}{}-{}", std::process::id(), now.as_nanos()));

        fs::create_dir(&root)?;
        let lock = File::create_new(root.join(LOCK))?;
        lock.lock()?;
        fs::create_dir(root.join(DATA))?;

        Ok(Self { root, lock })
    }

    pub fn data_directory(&self) -> PathBuf {
        self.root.join(DATA)
    }

    /// Deletes the folder. The browser processes let go of their files a moment
    /// after the webview is gone, so this keeps trying for a few seconds. What
    /// is still left after that is deleted by the next run.
    pub fn remove(self) {
        for _ in 0..25 {
            if remove_if_exists(&self.data_directory()).is_ok() {
                break;
            }
            thread::sleep(Duration::from_millis(200));
        }

        if self.data_directory().exists() {
            log::warn!("The private browser data is still in use; the next run deletes it");
            return;
        }

        // Windows does not delete open files.
        drop(self.lock);
        let _ = fs::remove_dir_all(&self.root);
    }
}

/// Deletes what earlier runs could not, for instance because they crashed.
fn remove_abandoned(parent: &Path) {
    let Ok(entries) = fs::read_dir(parent) else {
        return;
    };

    for entry in entries.flatten() {
        if !entry.file_name().to_string_lossy().starts_with(PREFIX) {
            continue;
        }

        let root = entry.path();
        let Ok(lock) = File::options().write(true).open(root.join(LOCK)) else {
            continue;
        };
        // Locked means that another window is still using it.
        if lock.try_lock().is_err() {
            continue;
        }

        // The lock file goes last: without it the folder would not be recognised
        // as abandoned the next time.
        if remove_if_exists(&root.join(DATA)).is_ok() {
            drop(lock);
            let _ = fs::remove_dir_all(&root);
        }
    }
}

fn remove_if_exists(directory: &Path) -> io::Result<()> {
    match fs::remove_dir_all(directory) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A directory standing in for the temporary files.
    struct Temp(PathBuf);

    impl Temp {
        fn new(name: &str) -> Self {
            let path =
                std::env::temp_dir().join(format!("tesla_auth-test-{}-{name}", std::process::id()));
            fs::create_dir(&path).unwrap();
            Self(path)
        }

        fn entries(&self) -> usize {
            fs::read_dir(&self.0).unwrap().count()
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn profile_with_cookies(temp: &Temp) -> PrivateProfile {
        let profile = PrivateProfile::create_in(&temp.0).unwrap();
        fs::write(profile.data_directory().join("Cookies"), "secret").unwrap();
        profile
    }

    #[test]
    fn removes_everything_when_done() {
        let temp = Temp::new("done");
        let profile = profile_with_cookies(&temp);
        assert_eq!(temp.entries(), 1);
        profile.remove();
        assert_eq!(temp.entries(), 0);
    }

    #[test]
    fn cleans_up_after_a_crash_but_not_under_a_running_app() {
        let temp = Temp::new("crash");
        let running = profile_with_cookies(&temp);
        // The end of a process releases its locks but deletes nothing.
        drop(profile_with_cookies(&temp));
        fs::create_dir(temp.0.join("someone-elses")).unwrap();
        assert_eq!(temp.entries(), 3);

        remove_abandoned(&temp.0);

        assert_eq!(temp.entries(), 2);
        assert!(running.data_directory().join("Cookies").exists());
        assert!(temp.0.join("someone-elses").exists());
    }
}
