//! Nondefault experimental filesystem adapter for a controlled local workspace.
//! Trusted host code supplies an already-open anchor. No normal CLI route.
#![forbid(unsafe_code)]

use absoluta_core::file_scope::{FileGrants, FileOperation, FileScope, RelativePath};
#[cfg(unix)]
use cap_fs_ext::OpenOptionsSyncExt;
use cap_fs_ext::{DirExt, FollowSymlinks, OpenOptionsFollowExt};
#[cfg(test)]
use cap_std::ambient_authority;
use cap_std::fs::{Dir, OpenOptions};
use std::ffi::OsStr;
#[cfg(test)]
use std::fs;
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;
#[cfg(test)]
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

mod identity;
mod write;
pub use write::{BoundProject as ControlledProject, ExecutionConfig, WriteFailure as AdapterError};

#[cfg(test)]
#[path = "../../tests/support/file_fixture.rs"]
mod fixtures;
#[cfg(test)]
use fixtures::{Fixture, grant};

const MAX_POC_READ_BYTES: usize = 1024 * 1024;
const MAX_SCAN_ENTRIES: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ReadFailure {
    InvalidPath,
    Denied,
    UnsafeObject,
    Unavailable,
    Limit,
    InvalidUtf8,
}

impl From<io::Error> for ReadFailure {
    fn from(_: io::Error) -> Self {
        // Don't expose arbitrary OS error messages, paths or payloads.
        Self::Unavailable
    }
}

#[derive(Debug, PartialEq, Eq)]
struct HandleFacts {
    directory: bool,
    regular: bool,
    device: u64,
    identity: u64,
    links: u64,
    len: u64,
    modified: SystemTime,
}

/// Inspect the already-opened object, not metadata from a fresh path.
#[cfg(unix)]
fn handle_facts(file: &File) -> Result<HandleFacts, ReadFailure> {
    use std::os::unix::fs::MetadataExt;
    let metadata = file.metadata()?;
    Ok(HandleFacts {
        directory: metadata.is_dir(),
        regular: metadata.is_file(),
        device: metadata.dev(),
        identity: metadata.ino(),
        links: metadata.nlink(),
        len: metadata.len(),
        modified: metadata.modified()?,
    })
}

#[cfg(windows)]
fn handle_facts(file: &File) -> Result<HandleFacts, ReadFailure> {
    use std::os::windows::fs::MetadataExt;

    // Stable, safe wrapper around native HANDLE queries. No ambient reopen.
    let metadata = file.metadata()?;
    // FILE_ATTRIBUTE_REPARSE_POINT, per Win32 file attribute constants.
    const REPARSE_POINT: u32 = 0x0400;
    if metadata.file_attributes() & REPARSE_POINT != 0 || !winapi_util::file::typ(file)?.is_disk() {
        return Err(ReadFailure::UnsafeObject);
    }
    let native = winapi_util::file::information(file)?;
    Ok(HandleFacts {
        directory: metadata.is_dir(),
        regular: metadata.is_file(),
        device: native.volume_serial_number(),
        identity: native.file_index(),
        links: native.number_of_links(),
        len: metadata.len(),
        modified: metadata.modified()?,
    })
}

fn verified_directory(dir: &Dir, expected_device: Option<u64>) -> Result<u64, ReadFailure> {
    // Clone the existing directory handle instead of opening its path again.
    let handle = dir.try_clone()?.into_std_file();
    let facts = handle_facts(&handle)?;
    if !facts.directory
        || facts.identity == 0
        || expected_device.is_some_and(|device| device != facts.device)
    {
        return Err(ReadFailure::UnsafeObject);
    }
    Ok(facts.device)
}

fn check_regular(facts: &HandleFacts, device: u64) -> Result<(), ReadFailure> {
    if !facts.regular
        || facts.directory
        || facts.device != device
        || facts.identity == 0
        || facts.links != 1
    {
        return Err(ReadFailure::UnsafeObject);
    }
    Ok(())
}

/// Read no more than max_bytes plus a one-byte overflow probe. Actual
/// bytes, not an earlier metadata size, control the memory bound.
fn read_bounded(reader: &mut impl Read, requested_max: usize) -> Result<Vec<u8>, ReadFailure> {
    let max_bytes = requested_max.min(MAX_POC_READ_BYTES);
    let mut bytes = Vec::new();
    let mut chunk = [0_u8; 8192];
    loop {
        let remaining = max_bytes - bytes.len();
        let limit = (remaining + 1).min(chunk.len());
        let count = reader.read(&mut chunk[..limit])?;
        if count == 0 {
            return Ok(bytes);
        }
        if count > remaining || count > limit {
            return Err(ReadFailure::Limit);
        }
        bytes
            .try_reserve_exact(count)
            .map_err(|_| ReadFailure::Limit)?;
        bytes.extend_from_slice(&chunk[..count]);
    }
}
