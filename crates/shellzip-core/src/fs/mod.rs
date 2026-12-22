//! Filesystem helpers used while packing and extracting.

pub mod metadata;
pub mod motw;
pub mod safe_path;
pub mod walk;

/// Rename `tmp` onto `dest`. When `replace` is false, an existing `dest` is an error.
pub fn install_temp(
    tmp: &std::path::Path,
    dest: &std::path::Path,
    replace: bool,
) -> std::io::Result<()> {
    match std::fs::symlink_metadata(dest) {
        Ok(_) if !replace => {
            return Err(std::io::Error::new(
                std::io::ErrorKind::AlreadyExists,
                format!("{} already exists", dest.display()),
            ));
        }
        Ok(_) => {
            #[cfg(windows)]
            std::fs::remove_file(dest)?;
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(err) => return Err(err),
    }
    std::fs::rename(tmp, dest)
}

/// Create `path` exclusively. Fails if the name already exists, including as a symlink.
pub fn create_new_file(path: &std::path::Path) -> std::io::Result<std::fs::File> {
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(safe_path::extend_long_path(path.to_path_buf()))
}

/// Mix process id, a counter, and the clock into a temp-file suffix.
pub fn unique_token() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static NEXT: AtomicU64 = AtomicU64::new(1);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    format!("{}.{id}.{nanos}", std::process::id())
}

/// Copy `src` to `dst` through `buf`, which is resized to 256 KiB.
pub fn copy_chunked(
    src: &mut dyn std::io::Read,
    dst: &mut dyn std::io::Write,
    buf: &mut Vec<u8>,
) -> std::io::Result<u64> {
    const CHUNK: usize = 256 * 1024;
    if buf.len() != CHUNK {
        buf.resize(CHUNK, 0);
    }
    let mut total = 0u64;
    loop {
        let n = src.read(buf)?;
        if n == 0 {
            break;
        }
        dst.write_all(&buf[..n])?;
        total += n as u64;
    }
    Ok(total)
}
