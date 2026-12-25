// Only the GUI opts in. Never persist raw Qt, helper or engine messages.
use std::{
    ffi::{c_char, CStr},
    fs::{self, DirBuilder, OpenOptions},
    io::{self, Write},
    os::unix::{
        fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
        io::AsRawFd,
    },
    path::{Path, PathBuf},
    sync::{Once, OnceLock},
    time::{SystemTime, UNIX_EPOCH},
};

static DIRECTORY: OnceLock<PathBuf> = OnceLock::new();
const LIMIT: u64 = 2 * 1024 * 1024;

fn append(dir: &Path, event: &str) -> io::Result<()> {
    DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    let guard = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
        .open(dir)?;
    let meta = guard.metadata()?;
    if meta.uid() != unsafe { libc::geteuid() } || meta.mode() & 0o077 != 0 {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    // Serialize rotation across GUI instances without waiting for another process.
    if unsafe { libc::flock(guard.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return Err(io::Error::last_os_error());
    }
    let path = dir.join("session.log");
    let open = || {
        OpenOptions::new()
            .create(true)
            .append(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(&path)
    };
    let mut file = open()?;
    let meta = file.metadata()?;
    if !meta.is_file()
        || meta.nlink() != 1
        || meta.uid() != unsafe { libc::geteuid() }
        || meta.mode() & 0o077 != 0
    {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let line = format!("{} pid={} {}\n", now, std::process::id(), event);
    if meta.len() + line.len() as u64 > LIMIT {
        fs::rename(&path, dir.join("session.log.1"))?;
        file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(path)?;
    }
    file.write_all(line.as_bytes())
}

pub(crate) fn log(event: &str) {
    static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());
    static WARNING: Once = Once::new();
    if let Some(dir) = DIRECTORY.get() {
        let Ok(_lock) = SERIAL.lock() else { return };
        if let Err(e) = append(dir, event) {
            WARNING.call_once(|| {
                let _ = writeln!(io::stderr(), "Diagnostic log unavailable: {e}");
            });
        }
    }
}

/// # Safety
/// The GUI supplies a valid NUL-terminated, sanitized UTF-8 event.
#[no_mangle]
pub unsafe extern "C" fn msl_log(message: *const c_char) {
    DIRECTORY.get_or_init(|| {
        let base = std::env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| {
                std::env::var_os("HOME")
                    .map(PathBuf::from)
                    .filter(|p| p.is_absolute())
                    .map(|p| p.join(".local/state"))
            });
        base.map(|p| p.join("MStorageEmulator/logs"))
            .unwrap_or_default()
    });
    if let Ok(event) = CStr::from_ptr(message).to_str() {
        log(event);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn private_rotation_and_symlink_refusal() {
        let dir = std::env::temp_dir().join(format!(
            "msl-log-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        append(&dir, "first").unwrap();
        let path = dir.join("session.log");
        assert_eq!(path.metadata().unwrap().mode() & 0o777, 0o600);
        OpenOptions::new()
            .write(true)
            .open(&path)
            .unwrap()
            .set_len(LIMIT)
            .unwrap();
        append(&dir, "second").unwrap();
        assert!(fs::read_to_string(&path).unwrap().contains("second"));
        let old = dir.join("session.log.1");
        assert_eq!(old.metadata().unwrap().len(), LIMIT);
        fs::remove_file(&path).unwrap();
        std::os::unix::fs::symlink(&old, &path).unwrap();
        assert!(append(&dir, "third").is_err());
        assert_eq!(old.metadata().unwrap().len(), LIMIT);
        fs::remove_dir_all(dir).unwrap();
    }
}
