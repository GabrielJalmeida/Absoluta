//! Contained filesystem adapter for the experimental local module project.
//!
//! The operator explicitly selects the root `.abs` file. Imports are then
//! resolved only as sibling `<identifier>.abs` files in that same directory.
//! This adapter only loads and checks the project; execution of the root
//! top level is the caller's explicit `run` decision. It does not grant
//! filesystem authority to
//! Absoluta code, search subdirectories, or provide a stable project ABI.

use std::ffi::OsStr;
use std::fs::File;
use std::io::Read;
use std::path::Path;

use absoluta_core::backend_project::{MAX_MODULE_NAME_BYTES, ModuleProject, ProjectError};
use absoluta_core::{Diagnostic, DiagnosticCode, FileId, SourceFile};
#[cfg(unix)]
use cap_fs_ext::OpenOptionsSyncExt;
use cap_fs_ext::{FollowSymlinks, OpenOptionsFollowExt};
use cap_std::ambient_authority;
use cap_std::fs::{Dir, OpenOptions};

const MAX_SCAN_ENTRIES_PER_LOOKUP: usize = 4096;
const MAX_SCAN_ENTRIES_PER_PROJECT: usize = 65_536;

pub struct LoadedModuleProject {
    pub project: ModuleProject,
    pub sources: Vec<SourceFile>,
}

#[derive(Debug)]
pub struct ModuleLoadError {
    pub diagnostic: Diagnostic,
    pub source: Option<SourceFile>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ReadFailure {
    Missing,
    UnsafeObject,
    TooLarge,
    InvalidUtf8,
    ScanLimit,
    Unavailable,
}

struct HandleFacts {
    directory: bool,
    regular: bool,
    device: u64,
    identity: u64,
    links: u64,
}

#[cfg(unix)]
fn handle_facts(file: &File) -> Result<HandleFacts, ReadFailure> {
    use std::os::unix::fs::MetadataExt;

    let metadata = file.metadata().map_err(|_| ReadFailure::Unavailable)?;
    Ok(HandleFacts {
        directory: metadata.is_dir(),
        regular: metadata.is_file(),
        device: metadata.dev(),
        identity: metadata.ino(),
        links: metadata.nlink(),
    })
}

#[cfg(windows)]
fn handle_facts(file: &File) -> Result<HandleFacts, ReadFailure> {
    use std::os::windows::fs::MetadataExt;

    const REPARSE_POINT: u32 = 0x0400;
    let metadata = file.metadata().map_err(|_| ReadFailure::Unavailable)?;
    if metadata.file_attributes() & REPARSE_POINT != 0
        || !winapi_util::file::typ(file)
            .map_err(|_| ReadFailure::Unavailable)?
            .is_disk()
    {
        return Err(ReadFailure::UnsafeObject);
    }
    let native = winapi_util::file::information(file).map_err(|_| ReadFailure::Unavailable)?;
    Ok(HandleFacts {
        directory: metadata.is_dir(),
        regular: metadata.is_file(),
        device: native.volume_serial_number(),
        identity: native.file_index(),
        links: native.number_of_links(),
    })
}

fn valid_module_name(name: &str) -> bool {
    if name.len() > MAX_MODULE_NAME_BYTES || name == "ai" {
        return false;
    }
    let mut bytes = name.bytes();
    bytes
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == b'_')
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

fn error(code: DiagnosticCode, message: impl Into<String>) -> ModuleLoadError {
    ModuleLoadError {
        diagnostic: Diagnostic::error(code, message, None),
        source: None,
    }
}

struct Reader {
    directory: Dir,
    device: u64,
    scan_remaining: usize,
    identities: Vec<(u64, u64)>,
    sources: Vec<(String, Vec<u8>)>,
    failure: Option<(String, ReadFailure)>,
}

impl Reader {
    fn exact_entry(&mut self, file_name: &str) -> Result<(), ReadFailure> {
        let budget = self.scan_remaining.min(MAX_SCAN_ENTRIES_PER_LOOKUP);
        if budget == 0 {
            return Err(ReadFailure::ScanLimit);
        }
        let mut entries = self
            .directory
            .entries()
            .map_err(|_| ReadFailure::Unavailable)?;
        for _ in 0..budget {
            self.scan_remaining -= 1;
            match entries.next() {
                Some(entry) => {
                    let entry = entry.map_err(|_| ReadFailure::Unavailable)?;
                    if entry.file_name().as_os_str() == OsStr::new(file_name) {
                        return Ok(());
                    }
                }
                None => return Err(ReadFailure::Missing),
            }
        }
        Err(ReadFailure::ScanLimit)
    }

    fn read(&mut self, file_name: &str, limit: usize) -> Option<Vec<u8>> {
        match self.read_inner(file_name, limit) {
            Ok(bytes) => {
                self.sources.push((file_name.to_owned(), bytes.clone()));
                Some(bytes)
            }
            Err(failure) => {
                self.failure = Some((file_name.to_owned(), failure));
                None
            }
        }
    }

    fn read_inner(&mut self, file_name: &str, limit: usize) -> Result<Vec<u8>, ReadFailure> {
        let Some(module_name) = file_name.strip_suffix(".abs") else {
            return Err(ReadFailure::UnsafeObject);
        };
        if !valid_module_name(module_name) {
            return Err(ReadFailure::UnsafeObject);
        }

        self.exact_entry(file_name)?;
        if !self
            .directory
            .symlink_metadata(file_name)
            .map_err(|_| ReadFailure::Unavailable)?
            .is_file()
        {
            return Err(ReadFailure::UnsafeObject);
        }

        let mut options = OpenOptions::new();
        options.read(true).follow(FollowSymlinks::No);
        #[cfg(unix)]
        options.nonblock(true);
        let mut file = self
            .directory
            .open_with(file_name, &options)
            .map_err(|_| ReadFailure::Unavailable)?
            .into_std();
        let facts = handle_facts(&file)?;
        if !facts.regular
            || facts.directory
            || facts.device != self.device
            || facts.identity == 0
            || facts.links != 1
            || self.identities.contains(&(facts.device, facts.identity))
        {
            return Err(ReadFailure::UnsafeObject);
        }
        self.identities.push((facts.device, facts.identity));

        let mut bytes = Vec::new();
        file.by_ref()
            .take(limit as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| ReadFailure::Unavailable)?;
        if bytes.len() > limit {
            return Err(ReadFailure::TooLarge);
        }
        if std::str::from_utf8(&bytes).is_err() {
            return Err(ReadFailure::InvalidUtf8);
        }
        Ok(bytes)
    }

    fn source_files(&self) -> Vec<SourceFile> {
        self.sources
            .iter()
            .enumerate()
            .filter_map(|(index, (name, bytes))| {
                SourceFile::from_bytes(FileId::new(index as u32 + 1), name.clone(), bytes.clone())
                    .ok()
            })
            .collect()
    }
}

fn source_at(sources: Vec<SourceFile>, module: usize) -> Option<SourceFile> {
    sources.into_iter().nth(module)
}

fn map_project_error(
    project_error: ProjectError,
    reader: &Reader,
    root_name: &str,
) -> ModuleLoadError {
    let sources = reader.source_files();
    let (code, message, source) = match project_error {
        ProjectError::ModuleCount => (
            DiagnosticCode::UnsupportedFeature,
            "module project exceeds the module limit".to_owned(),
            None,
        ),
        ProjectError::SourceBudget => (
            DiagnosticCode::SourceTooLarge,
            "module project exceeds the source budget".to_owned(),
            None,
        ),
        ProjectError::SourceUnavailable { module } => {
            let fallback_name = sources
                .get(module)
                .map(|source| source.name().to_owned())
                .unwrap_or_else(|| format!("{root_name}.abs"));
            let (file_name, failure) = reader
                .failure
                .clone()
                .unwrap_or((fallback_name, ReadFailure::Unavailable));
            let (code, message) = match failure {
                ReadFailure::Missing => (
                    DiagnosticCode::SourceUnavailable,
                    format!("module file '{file_name}' is unavailable"),
                ),
                ReadFailure::UnsafeObject => (
                    DiagnosticCode::SourceUnavailable,
                    format!("module file '{file_name}' is not a contained regular file"),
                ),
                ReadFailure::TooLarge => (
                    DiagnosticCode::SourceTooLarge,
                    format!("module file '{file_name}' exceeds the source budget"),
                ),
                ReadFailure::InvalidUtf8 => (
                    DiagnosticCode::InvalidUtf8,
                    format!("module file '{file_name}' is not valid UTF-8"),
                ),
                ReadFailure::ScanLimit => (
                    DiagnosticCode::SourceUnavailable,
                    "module directory exceeds the contained scan limit".to_owned(),
                ),
                ReadFailure::Unavailable => (
                    DiagnosticCode::SourceUnavailable,
                    format!("module file '{file_name}' is unavailable"),
                ),
            };
            (code, message, None)
        }
        ProjectError::InvalidName { module } => (
            DiagnosticCode::InvalidArgument,
            "module name is invalid for a local project".to_owned(),
            source_at(sources, module),
        ),
        ProjectError::DuplicateName { module } => (
            DiagnosticCode::NameConflict,
            "module names collide, including by letter case".to_owned(),
            source_at(sources, module),
        ),
        ProjectError::DuplicateSource { .. } => (
            DiagnosticCode::InternalError,
            "module sources have duplicate identities".to_owned(),
            None,
        ),
        ProjectError::ImportCount { module } => (
            DiagnosticCode::UnsupportedFeature,
            "module exceeds the import limit".to_owned(),
            source_at(sources, module),
        ),
        ProjectError::UnknownImport { module } => (
            DiagnosticCode::UndefinedName,
            "imported module is unavailable".to_owned(),
            source_at(sources, module),
        ),
        ProjectError::DuplicateImport { module } => (
            DiagnosticCode::NameConflict,
            "module imports the same module more than once".to_owned(),
            source_at(sources, module),
        ),
        ProjectError::Cycle => (
            DiagnosticCode::UnsupportedFeature,
            "module imports form a cycle".to_owned(),
            None,
        ),
        ProjectError::ExecutableTopLevel { module } => (
            DiagnosticCode::UnsupportedFeature,
            "imported project modules may contain only declarations".to_owned(),
            source_at(sources, module),
        ),
        ProjectError::ExportCount { module } => (
            DiagnosticCode::InvalidArgument,
            "module export allowlist exceeds the limit".to_owned(),
            source_at(sources, module),
        ),
        ProjectError::UnknownExport { module } => (
            DiagnosticCode::UndefinedName,
            "allowlisted export is not a public function in the root module".to_owned(),
            source_at(sources, module),
        ),
        ProjectError::InvalidExport { module, .. } => (
            DiagnosticCode::UnsupportedFeature,
            "allowlisted export is not admissible as a pure project entrypoint".to_owned(),
            source_at(sources, module),
        ),
        ProjectError::Compile { module, diagnostic } => {
            let source = diagnostic
                .primary_span
                .and_then(|span| {
                    sources
                        .into_iter()
                        .find(|source| source.id() == span.file_id())
                })
                .or_else(|| source_at(reader.source_files(), module));
            return ModuleLoadError { diagnostic, source };
        }
        ProjectError::UnknownModule
        | ProjectError::NotImported
        | ProjectError::NotExported
        | ProjectError::Invocation(_) => (
            DiagnosticCode::InternalError,
            "module project loading failed internally".to_owned(),
            None,
        ),
    };
    ModuleLoadError {
        diagnostic: Diagnostic::error(code, message, None),
        source,
    }
}

/// Load a contained local module project rooted at an operator-selected file.
///
/// `exports` is the host allowlist for public root functions. It does not
/// grant effects; Core still rejects non-pure or otherwise inadmissible
/// entrypoints. Passing no exports is sufficient for static project checking.
pub fn load_module_project(
    root_path: &Path,
    exports: &[&str],
) -> Result<LoadedModuleProject, ModuleLoadError> {
    if root_path.extension() != Some(OsStr::new("abs")) {
        return Err(error(
            DiagnosticCode::InvalidArgument,
            "expected .abs project root file",
        ));
    }
    let Some(root_name) = root_path.file_stem().and_then(OsStr::to_str) else {
        return Err(error(
            DiagnosticCode::InvalidArgument,
            "project root file name must be a valid module name",
        ));
    };
    if !valid_module_name(root_name) {
        return Err(error(
            DiagnosticCode::InvalidArgument,
            "project root file name must be a valid module name",
        ));
    }

    let parent = root_path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let directory = Dir::open_ambient_dir(parent, ambient_authority()).map_err(|_| {
        error(
            DiagnosticCode::SourceUnavailable,
            "project directory is unavailable",
        )
    })?;
    let directory_file = directory
        .try_clone()
        .map_err(|_| {
            error(
                DiagnosticCode::SourceUnavailable,
                "project directory is unavailable",
            )
        })?
        .into_std_file();
    let directory_facts = handle_facts(&directory_file).map_err(|_| {
        error(
            DiagnosticCode::SourceUnavailable,
            "project directory is unavailable",
        )
    })?;
    if !directory_facts.directory || directory_facts.identity == 0 {
        return Err(error(
            DiagnosticCode::SourceUnavailable,
            "project directory is unavailable",
        ));
    }

    let mut reader = Reader {
        directory,
        device: directory_facts.device,
        scan_remaining: MAX_SCAN_ENTRIES_PER_PROJECT,
        identities: Vec::new(),
        sources: Vec::new(),
        failure: None,
    };
    let project = ModuleProject::load_with(root_name, exports, |file_name, limit| {
        reader.read(file_name, limit)
    })
    .map_err(|project_error| map_project_error(project_error, &reader, root_name))?;

    Ok(LoadedModuleProject {
        project,
        sources: reader.source_files(),
    })
}
