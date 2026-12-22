//! ZIP listing, testing, and extraction.

use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use chrono::TimeZone;
use zip::ZipArchive;

use super::policy::{
    Budget, Destination, copy_limited, destination, mark_extracted, may_replace, read_link_target,
    restore_entry_time, symlink_destination, write_atomic_replace,
};
use crate::entry::{Entry, EntryKind};
use crate::error::Error;
use crate::hash::{Blake2spWriter, CrcWriter};
use crate::options::{ConflictDecider, ExtractOpts, ExtractReport, TestReport};
use crate::progress::{ProgressReader, ProgressSink};
use zip::HasZipMetadata;

/// List every ZIP member. Symlink targets are read when they are small.
///
/// `hash` streams each file payload through BLAKE2sp.
/// Upper bound on ZIP members kept in a listing. Matches the 7z default.
const MAX_ZIP_ENTRIES: usize = 1_000_000;

pub fn list_zip(
    path: &Path,
    hash: bool,
    password: Option<&crate::crypto::Password>,
) -> Result<Vec<Entry>, Error> {
    let mut archive = open_zip(path)?;
    refuse_huge_zip(&archive, path)?;
    let mut entries = Vec::with_capacity(archive.len());
    for index in 0..archive.len() {
        let encrypted = archive
            .by_index_raw(index)
            .map(|file| file.encrypted())
            .map_err(|err| annotate(err, path))?;
        let mut file = if encrypted {
            archive
                .by_index_raw(index)
                .map_err(|err| annotate(err, path))?
        } else {
            archive.by_index(index).map_err(|err| annotate(err, path))?
        };
        let mut entry = entry_from(&mut file)?;
        if hash && entry.kind == EntryKind::File && !entry.encrypted {
            entry.blake2sp = Some(hash_capped(
                path,
                &entry.path,
                entry.size,
                entry.packed_size,
                &mut file,
            )?);
        } else if hash && entry.kind == EntryKind::File && entry.encrypted {
            drop(file);
            if let Some(password) = password {
                let mut file = archive
                    .by_index_decrypt(index, password.expose().as_bytes())
                    .map_err(|err| annotate(err, path))?;
                entry.blake2sp = Some(hash_capped(
                    path,
                    &entry.path,
                    entry.size,
                    entry.packed_size,
                    &mut file,
                )?);
            }
        }
        entries.push(entry);
    }
    Ok(entries)
}

/// Decode every member and compare CRC32 values.
pub fn test_zip(
    path: &Path,
    password: Option<&crate::crypto::Password>,
    progress: &dyn ProgressSink,
    limits: &crate::options::ReadLimits,
) -> Result<TestReport, Error> {
    let mut archive = open_zip(path)?;
    refuse_huge_zip(&archive, path)?;
    let mut total = 0u64;
    for index in 0..archive.len() {
        let size = archive
            .by_index_raw(index)
            .map(|file| file.size())
            .map_err(|err| annotate(err, path))?;
        total = total.checked_add(size).ok_or_else(|| {
            Error::Archive(format!(
                "ZIP member sizes overflow while testing {}",
                path.display()
            ))
        })?;
    }
    progress.begin(&format!("test {}", path.display()), total);
    let mut report = TestReport::default();
    let mut budget = Budget::for_archive(path, limits.max_bytes, limits.max_ratio);
    for index in 0..archive.len() {
        crate::progress::ensure_running(progress)?;
        let file = archive
            .by_index_raw(index)
            .map_err(|err| annotate(err, path))?;
        let name = file.name().to_string();
        report.entries += 1;
        if file.is_dir() {
            progress.begin_entry(&name, 0);
            progress.end_entry();
            continue;
        }
        let encrypted = file.encrypted();
        if encrypted && password.is_none() {
            report.encrypted.push(name);
            continue;
        }
        let mut file = if encrypted {
            drop(file);
            let password = password.ok_or_else(|| Error::Encrypted(name.clone()))?;
            archive
                .by_index_decrypt(index, password.expose().as_bytes())
                .map_err(|err| annotate(err, path))?
        } else {
            drop(file);
            archive.by_index(index).map_err(|err| annotate(err, path))?
        };
        let declared = file.size();
        let packed = file.compressed_size();
        budget.reserve(declared, Some(packed))?;
        progress.begin_entry(&name, declared);
        let expected = file.crc32();
        let mut hasher = CrcWriter::new();
        let mut reader = ProgressReader::new(&mut file, progress);
        if let Err(err) = copy_limited(&mut reader, &mut hasher, &mut budget, &name) {
            match err {
                Error::BadChecksum { entry } => report.checksums.push(entry),
                other => return Err(other),
            }
            continue;
        }
        report.bytes += hasher.bytes;
        // WinZip AE-2 stores a zero CRC and authenticates with HMAC. A
        // successful decrypt already checked that tag.
        if !(encrypted && expected == 0) && hasher.crc() != expected {
            report.checksums.push(name);
        }
        progress.end_entry();
    }
    Ok(report)
}

/// Extract selected members. `selected` receives the raw archive name.
pub fn extract_zip(
    path: &Path,
    opts: &ExtractOpts,
    decide: Option<&ConflictDecider<'_>>,
    selected: &dyn Fn(&str) -> bool,
    progress: &dyn ProgressSink,
) -> Result<ExtractReport, Error> {
    let mut archive = open_zip(path)?;
    refuse_huge_zip(&archive, path)?;
    let mut chosen = Vec::new();
    let mut total = 0u64;
    for index in 0..archive.len() {
        let file = archive
            .by_index_raw(index)
            .map_err(|err| annotate(err, path))?;
        if selected(file.name()) {
            total = total.checked_add(file.size()).ok_or_else(|| {
                Error::Archive(format!(
                    "ZIP member sizes overflow while extracting {}",
                    path.display()
                ))
            })?;
            chosen.push(index);
        }
    }
    progress.begin(&format!("extract {}", path.display()), total);
    let mut report = ExtractReport::default();
    let mut budget = Budget::for_archive(path, opts.max_bytes, opts.max_ratio);
    for index in chosen {
        crate::progress::ensure_running(progress)?;
        let file = archive
            .by_index_raw(index)
            .map_err(|err| annotate(err, path))?;
        let name = file.name().to_string();
        let encrypted = file.encrypted();
        if encrypted && opts.skip_encrypted {
            report.skipped += 1;
            report
                .warnings
                .push(format!("skipped encrypted entry `{name}`"));
            continue;
        }
        let mut file = if encrypted {
            drop(file);
            let Some(password) = opts.password.as_ref() else {
                return Err(Error::Encrypted(name));
            };
            archive
                .by_index_decrypt(index, password.expose().as_bytes())
                .map_err(|err| annotate(err, path))?
        } else {
            drop(file);
            archive.by_index(index).map_err(|err| annotate(err, path))?
        };
        let declared = file.size();
        let packed = file.compressed_size();
        progress.begin_entry(&name, declared);
        budget.reserve(declared, Some(packed))?;
        if file.is_dir() {
            if !opts.flat {
                match destination(&name, opts, false, true, None, decide)? {
                    Destination::Skip => report.skipped += 1,
                    Destination::Write(_) => report.extracted += 1,
                }
            } else {
                report.extracted += 1;
            }
            progress.end_entry();
            continue;
        }
        if file.is_symlink() {
            let mut reader = ProgressReader::new(&mut file, progress);
            let target = read_link_target(&mut reader, &name)?;
            budget.charge(target.len() as u64)?;
            let link = symlink_destination(&name, target.trim_end_matches('\0'), opts)?;
            match crate::fs::metadata::create_symlink(&link.target, &link.path) {
                Ok(()) => report.extracted += 1,
                Err(err) => report.warnings.push(format!("{err}")),
            }
            progress.end_entry();
            continue;
        }
        let modified = zip_time(file.last_modified());
        match destination(&name, opts, opts.flat, false, modified, decide)? {
            Destination::Skip => report.skipped += 1,
            Destination::Write(dest) => {
                let mode = file.unix_mode();
                write_atomic_replace(&dest, opts.keep_broken, may_replace(opts, &dest), |out| {
                    let mut reader = ProgressReader::new(&mut file, progress);
                    copy_limited(&mut reader, out, &mut budget, &name)?;
                    Ok(())
                })?;
                if let Err(err) = restore_entry_time(&dest, modified, opts) {
                    report.warnings.push(err.to_string());
                }
                if let Some(mode) = mode
                    && let Err(err) = crate::fs::metadata::restore_mode(&dest, mode)
                {
                    report.warnings.push(err.to_string());
                }
                if let Err(err) = mark_extracted(path, &dest, opts) {
                    report.warnings.push(err.to_string());
                }
                report.extracted += 1;
            }
        }
        progress.end_entry();
    }
    Ok(report)
}

/// Copy one member, by index, into `sink`.
pub fn extract_zip_index(
    path: &Path,
    index: usize,
    sink: &mut dyn Write,
    password: Option<&crate::crypto::Password>,
    progress: &dyn ProgressSink,
) -> Result<(u64, u32), Error> {
    let mut archive = open_zip(path)?;
    let encrypted = archive
        .by_index_raw(index)
        .map(|file| file.encrypted())
        .map_err(|err| annotate(err, path))?;
    let mut file = if encrypted {
        let Some(password) = password else {
            let name = archive
                .by_index_raw(index)
                .map(|file| file.name().to_string())
                .unwrap_or_else(|_| index.to_string());
            return Err(Error::Encrypted(name));
        };
        archive
            .by_index_decrypt(index, password.expose().as_bytes())
            .map_err(|err| annotate(err, path))?
    } else {
        archive.by_index(index).map_err(|err| annotate(err, path))?
    };
    let name = file.name().to_string();
    let declared = file.size();
    let packed = file.compressed_size();
    progress.begin_entry(&name, declared);
    let mut budget = Budget::for_archive(
        path,
        crate::options::DEFAULT_MAX_BYTES,
        crate::options::DEFAULT_MAX_RATIO,
    );
    budget.reserve(declared, Some(packed))?;
    let mut hasher = CrcWriter::new();
    {
        let mut reader = ProgressReader::new(&mut file, progress);
        let mut tee = Tee {
            left: &mut hasher,
            right: sink,
        };
        copy_limited(&mut reader, &mut tee, &mut budget, &name)?;
    }
    progress.end_entry();
    if !(file.encrypted() && file.crc32() == 0) && hasher.crc() != file.crc32() {
        return Err(Error::BadChecksum { entry: name });
    }
    Ok((hasher.bytes, hasher.crc()))
}

type Source = crate::sfx::Section<File>;

fn open_zip(path: &Path) -> Result<ZipArchive<Source>, Error> {
    let file = crate::sfx::open_section(path)?;
    ZipArchive::new(file).map_err(|err| annotate(err, path))
}

fn refuse_huge_zip(archive: &ZipArchive<Source>, path: &Path) -> Result<(), Error> {
    if archive.len() > MAX_ZIP_ENTRIES {
        return Err(Error::Archive(format!(
            "ZIP {} has {} members; the listing cap is {MAX_ZIP_ENTRIES}",
            path.display(),
            archive.len()
        )));
    }
    Ok(())
}

fn hash_capped(
    archive: &Path,
    name: &str,
    declared: Option<u64>,
    packed: Option<u64>,
    src: &mut dyn Read,
) -> Result<[u8; 32], Error> {
    let mut budget = Budget::for_archive(
        archive,
        crate::options::DEFAULT_MAX_BYTES,
        crate::options::DEFAULT_MAX_RATIO,
    );
    if let Some(size) = declared {
        budget.reserve(size, packed)?;
    }
    let mut blake = Blake2spWriter::new();
    copy_limited(src, &mut blake, &mut budget, name)?;
    Ok(blake.finish())
}

fn annotate(err: zip::result::ZipError, path: &Path) -> Error {
    match Error::from(err) {
        Error::Archive(message) => Error::Archive(format!("{message} ({})", path.display())),
        other => other,
    }
}

fn entry_from(file: &mut zip::read::ZipFile<'_, Source>) -> Result<Entry, Error> {
    let path = file.name().trim_end_matches('/').to_string();
    let kind = if file.is_symlink() {
        EntryKind::Symlink
    } else if file.is_dir() {
        EntryKind::Dir
    } else {
        EntryKind::File
    };
    let link_target = if kind == EntryKind::Symlink && !file.encrypted() && file.size() <= 8192 {
        let mut text = String::new();
        file.read_to_string(&mut text)
            .map_err(|err| Error::io(format!("read symlink {path}"), err))?;
        Some(text.trim_end_matches('\0').to_string())
    } else {
        None
    };
    Ok(Entry {
        path,
        kind,
        size: Some(file.size()),
        packed_size: Some(file.compressed_size()),
        modified: zip_time(file.last_modified()),
        mode: file.unix_mode(),
        crc32: Some(file.crc32()),
        method: Some(method_name(file.compression())),
        host_os: Some(host_label(&format!("{:?}", file.get_metadata().system))),
        blake2sp: None,
        link_target,
        encrypted: file.encrypted(),
        solid: false,
        dictionary: None,
    })
}

fn host_label(system: &str) -> String {
    match system {
        "Dos" => "DOS".to_string(),
        "Unix" => "Unix".to_string(),
        other => other.to_string(),
    }
}

fn method_name(method: zip::CompressionMethod) -> String {
    if method == zip::CompressionMethod::Stored {
        "store".to_string()
    } else if method == zip::CompressionMethod::Deflated {
        "deflate".to_string()
    } else if method == zip::CompressionMethod::Zstd {
        "zstd".to_string()
    } else {
        format!("{method:?}")
    }
}

fn zip_time(stamp: Option<zip::DateTime>) -> Option<SystemTime> {
    let stamp = stamp?;
    let naive = chrono::NaiveDate::from_ymd_opt(
        i32::from(stamp.year()),
        u32::from(stamp.month()),
        u32::from(stamp.day()),
    )?
    .and_hms_opt(
        u32::from(stamp.hour()),
        u32::from(stamp.minute()),
        u32::from(stamp.second()),
    )?;
    let local = chrono::Local.from_local_datetime(&naive).single()?;
    let secs = local.timestamp();
    if secs < 0 {
        return None;
    }
    Some(UNIX_EPOCH + std::time::Duration::from_secs(secs as u64))
}

struct Tee<'a> {
    left: &'a mut CrcWriter,
    right: &'a mut dyn Write,
}

impl Write for Tee<'_> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.left.write_all(buf)?;
        self.right.write_all(buf)?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.left.flush()?;
        self.right.flush()
    }
}
