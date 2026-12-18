//! ZIP reading and writing for `.crapp`.
//!
//! The manifest prelude is written before the ZIP and rawzip is told its
//! starting offset, so every local-header and central-directory offset is
//! prelude-correct by construction. rawzip always writes a data descriptor
//! for file entries; that is the one documented deviation from the brief.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{self, Read, Write};
use std::path::Path;

use rawzip::{CompressionMethod, ZipArchive, ZipArchiveWriter};

use super::manifest::Warning;
use super::paths;
use super::project::Entry;
use super::{CrappError, MAX_ENTRIES, MAX_ENTRY_BYTES, MAX_TOTAL_BYTES};

pub fn read_zip(
    bytes: &[u8],
    prelude_len: usize,
) -> Result<(BTreeMap<String, Entry>, Vec<Warning>), CrappError> {
    let archive = ZipArchive::from_slice(bytes)
        .map_err(|error| CrappError::Zip(format!("could not read the ZIP payload: {error}")))?;

    if !archive.comment().as_bytes().is_empty() {
        return Err(CrappError::ArchiveComment {
            bytes: archive.comment().as_bytes().len(),
        });
    }

    let declared = declared_central_directory_offset(bytes, archive.eocd_offset())?;
    if declared != archive.directory_offset() {
        return Err(CrappError::OffsetMismatch {
            area: "central directory".to_string(),
            declared,
            actual: archive.directory_offset(),
            prelude: prelude_len,
        });
    }
    if archive.directory_offset() < prelude_len as u64 {
        return Err(CrappError::OffsetMismatch {
            area: "central directory".to_string(),
            declared,
            actual: archive.directory_offset(),
            prelude: prelude_len,
        });
    }

    let mut entries = BTreeMap::new();
    let warnings = Vec::new();
    let mut records = Vec::new();
    let mut entries_iter = archive.entries();
    let mut total_bytes = 0u64;

    while let Some(record) = entries_iter.next_entry().map_err(|error| {
        CrappError::Zip(format!("could not read the central directory: {error}"))
    })? {
        if records.len() >= MAX_ENTRIES {
            return Err(CrappError::Limit(format!(
                "the application has more than {MAX_ENTRIES} entries"
            )));
        }

        let raw_path = record.file_path();
        let path =
            std::str::from_utf8(raw_path.as_bytes()).map_err(|_| CrappError::InvalidPath {
                path: format!("{:?}", raw_path.as_bytes()),
                detail: "entry names must be valid UTF-8".to_string(),
            })?;
        let is_dir = record.is_dir();
        let model_path = if is_dir {
            path.strip_suffix('/')
                .ok_or_else(|| CrappError::InvalidPath {
                    path: path.to_string(),
                    detail: "directory entries must end with '/'".to_string(),
                })?
        } else {
            path
        };
        paths::validate_entry_path(model_path, is_dir).map_err(|error| {
            CrappError::InvalidPath {
                path: model_path.to_string(),
                detail: error.0,
            }
        })?;

        if !record.comment().as_bytes().is_empty() {
            return Err(CrappError::EntryComment {
                path: model_path.to_string(),
            });
        }
        if record.flags().is_encrypted() || record.flags().has_strong_encryption() {
            return Err(CrappError::Encrypted {
                path: model_path.to_string(),
            });
        }
        if record.mode().is_symlink() {
            return Err(CrappError::Symlink {
                path: model_path.to_string(),
            });
        }
        let method = record.compression_method();
        if method != CompressionMethod::STORE && method != CompressionMethod::DEFLATE {
            return Err(CrappError::UnsupportedCompression {
                path: model_path.to_string(),
                method: method.as_u16(),
            });
        }

        let size = record.uncompressed_size_hint();
        if size > MAX_ENTRY_BYTES {
            return Err(CrappError::Limit(format!(
                "'{model_path}' declares {size} bytes; the host limit is {MAX_ENTRY_BYTES}"
            )));
        }
        total_bytes = total_bytes
            .checked_add(size)
            .ok_or_else(|| CrappError::Limit("the declared entry sizes overflow".to_string()))?;
        if total_bytes > MAX_TOTAL_BYTES {
            return Err(CrappError::Limit(format!(
                "the application declares more than {MAX_TOTAL_BYTES} uncompressed bytes"
            )));
        }

        let entry = if is_dir {
            Entry::Dir
        } else {
            let local = archive.get_entry(record.wayfinder()).map_err(|error| {
                CrappError::Zip(format!(
                    "could not read the local header for '{model_path}': {error}"
                ))
            })?;
            let data = local.data();
            let mut out = Vec::with_capacity(size as usize);
            match method {
                CompressionMethod::STORE => {
                    let mut reader = local.verifying_reader(io::Cursor::new(data));
                    reader
                        .read_to_end(&mut out)
                        .map_err(|error| CrappError::EntryData {
                            path: model_path.to_string(),
                            detail: error.to_string(),
                        })?;
                }
                CompressionMethod::DEFLATE => {
                    let decoder = flate2::read::DeflateDecoder::new(data);
                    let mut reader = local.verifying_reader(decoder);
                    reader
                        .read_to_end(&mut out)
                        .map_err(|error| CrappError::EntryData {
                            path: model_path.to_string(),
                            detail: error.to_string(),
                        })?;
                }
                _ => unreachable!(),
            }
            if out.len() as u64 != size {
                return Err(CrappError::EntryData {
                    path: model_path.to_string(),
                    detail: format!("size mismatch: expected {size}, got {}", out.len()),
                });
            }
            Entry::File(out)
        };

        if entries.insert(model_path.to_string(), entry).is_some() {
            return Err(CrappError::DuplicateEntry {
                path: model_path.to_string(),
            });
        }
        records.push((model_path.to_string(), record.local_header_offset()));
    }

    check_local_header_offsets(bytes, prelude_len, &records, archive.directory_offset())?;
    check_prefix_conflicts(&entries)?;

    Ok((entries, warnings))
}

fn check_prefix_conflicts(entries: &BTreeMap<String, Entry>) -> Result<(), CrappError> {
    let files: BTreeSet<&str> = entries
        .iter()
        .filter_map(|(path, entry)| match entry {
            Entry::File(_) => Some(path.as_str()),
            Entry::Dir => None,
        })
        .collect();
    for path in entries.keys() {
        let mut parent = paths::split_parent(path).0;
        while !parent.is_empty() {
            if files.contains(parent) {
                return Err(CrappError::PathConflict {
                    path: path.clone(),
                    conflict: parent.to_string(),
                });
            }
            parent = paths::split_parent(parent).0;
        }
    }
    Ok(())
}

fn check_local_header_offsets(
    bytes: &[u8],
    prelude_len: usize,
    records: &[(String, u64)],
    directory_offset: u64,
) -> Result<(), CrappError> {
    if records.is_empty() {
        if directory_offset != prelude_len as u64 {
            return Err(CrappError::OffsetMismatch {
                area: "empty central directory".to_string(),
                declared: directory_offset,
                actual: prelude_len as u64,
                prelude: prelude_len,
            });
        }
        return Ok(());
    }

    let mut minimum = u64::MAX;
    for (path, offset) in records {
        if *offset < prelude_len as u64 {
            return Err(CrappError::OffsetMismatch {
                area: "local header".to_string(),
                declared: *offset,
                actual: prelude_len as u64,
                prelude: prelude_len,
            });
        }
        minimum = minimum.min(*offset);
        let start = *offset as usize;
        if bytes.get(start..start + 4) != Some(b"PK\x03\x04") {
            return Err(CrappError::OffsetMismatch {
                area: format!("local header for '{path}'"),
                declared: *offset,
                actual: prelude_len as u64,
                prelude: prelude_len,
            });
        }
    }
    if minimum != prelude_len as u64 {
        return Err(CrappError::OffsetMismatch {
            area: "first local header".to_string(),
            declared: minimum,
            actual: prelude_len as u64,
            prelude: prelude_len,
        });
    }
    Ok(())
}

fn declared_central_directory_offset(bytes: &[u8], eocd_offset: u64) -> Result<u64, CrappError> {
    let eocd = eocd_offset as usize;
    let field = |offset: usize| -> Result<&[u8], CrappError> {
        bytes.get(offset..offset + 4).ok_or_else(|| {
            CrappError::Zip("the end of central directory record is truncated".to_string())
        })
    };
    let classic = u32::from_le_bytes(field(eocd + 16)?.try_into().unwrap());
    let size = u32::from_le_bytes(field(eocd + 12)?.try_into().unwrap());
    let count = u16::from_le_bytes(
        bytes
            .get(eocd + 10..eocd + 12)
            .ok_or_else(|| CrappError::Zip("the EOCD record is truncated".to_string()))?
            .try_into()
            .unwrap(),
    );
    if classic != u32::MAX && size != u32::MAX && count != u16::MAX {
        return Ok(u64::from(classic));
    }

    // ZIP64: the locator sits immediately before the classic EOCD record.
    if eocd < 20 {
        return Err(CrappError::Zip("the ZIP64 locator is missing".to_string()));
    }
    let locator = eocd - 20;
    if bytes.get(locator..locator + 4) != Some(b"PK\x06\x07") {
        return Err(CrappError::Zip(
            "the ZIP64 end-of-central-directory locator is missing".to_string(),
        ));
    }
    let zip64_offset = u64::from_le_bytes(
        bytes
            .get(locator + 8..locator + 16)
            .ok_or_else(|| CrappError::Zip("the ZIP64 locator is truncated".to_string()))?
            .try_into()
            .unwrap(),
    );
    let zip64 = zip64_offset as usize;
    if bytes.get(zip64..zip64 + 4) != Some(b"PK\x06\x06") {
        return Err(CrappError::OffsetMismatch {
            area: "ZIP64 end of central directory".to_string(),
            declared: zip64_offset,
            actual: 0,
            prelude: 0,
        });
    }
    let cd_offset = u64::from_le_bytes(
        bytes
            .get(zip64 + 48..zip64 + 56)
            .ok_or_else(|| CrappError::Zip("the ZIP64 EOCD record is truncated".to_string()))?
            .try_into()
            .unwrap(),
    );
    Ok(cd_offset)
}

pub fn write_zip(
    manifest: &super::manifest::Manifest,
    entries: &BTreeMap<String, Entry>,
) -> Result<Vec<u8>, CrappError> {
    let manifest_text = manifest.canonical_toml()?;
    let mut out = Vec::new();
    out.extend_from_slice(manifest_text.as_bytes());
    out.push(0);
    let prelude_len = out.len() as u64;

    let mut archive = ZipArchiveWriter::builder()
        .with_offset(prelude_len)
        .build(&mut out);
    archive.set_comment(Vec::new());

    for (path, entry) in entries {
        match entry {
            Entry::Dir => {
                let directory = format!("{path}/");
                archive
                    .new_dir(directory.as_str())
                    .create()
                    .map_err(|error| {
                        CrappError::Write(format!("could not add folder '{path}': {error}"))
                    })?;
            }
            Entry::File(bytes) => {
                let (mut entry_writer, config) = archive
                    .new_file(path.as_str())
                    .compression_method(CompressionMethod::DEFLATE)
                    .start()
                    .map_err(|error| {
                        CrappError::Write(format!("could not add file '{path}': {error}"))
                    })?;
                let encoder = flate2::write::DeflateEncoder::new(
                    &mut entry_writer,
                    flate2::Compression::new(6),
                );
                let mut writer = config.wrap(encoder);
                writer.write_all(bytes).map_err(|error| {
                    CrappError::Write(format!("could not write '{path}': {error}"))
                })?;
                let (encoder, descriptor) = writer.finish().map_err(|error| {
                    CrappError::Write(format!("could not finish '{path}': {error}"))
                })?;
                encoder.finish().map_err(|error| {
                    CrappError::Write(format!("could not finish compressing '{path}': {error}"))
                })?;
                entry_writer.finish(descriptor).map_err(|error| {
                    CrappError::Write(format!("could not finish '{path}': {error}"))
                })?;
            }
        }
    }

    archive
        .finish()
        .map_err(|error| CrappError::Write(format!("could not finish the ZIP: {error}")))?;
    Ok(out)
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), CrappError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| CrappError::Io {
            path: parent.to_path_buf(),
            detail: error.to_string(),
        })?;
    }
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("application.crapp");
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let temp = path.with_file_name(format!(".{name}.{}.{}.tmp", std::process::id(), unique));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)
        .map_err(|error| CrappError::Io {
            path: temp.clone(),
            detail: error.to_string(),
        })?;
    if let Err(error) = file.write_all(bytes).and_then(|_| file.sync_all()) {
        let _ = fs::remove_file(&temp);
        return Err(CrappError::Io {
            path: temp,
            detail: error.to_string(),
        });
    }
    drop(file);

    #[cfg(target_os = "windows")]
    {
        if path.exists() {
            let _ = fs::remove_file(path);
        }
    }

    if let Err(error) = fs::rename(&temp, path) {
        let _ = fs::remove_file(&temp);
        return Err(CrappError::Io {
            path: path.to_path_buf(),
            detail: error.to_string(),
        });
    }
    Ok(())
}
