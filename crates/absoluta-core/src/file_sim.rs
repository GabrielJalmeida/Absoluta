//! In-memory filesystem for strict dry-run and internal tests. No OS paths,
//! file handles, environment or live adapter. Public fixtures are open-world.
//! A lexical match here is not evidence of physical filesystem containment.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use crate::checker::{CheckedExpr, CheckedExprKind, CheckedProgram, CheckedStmt, CheckedStmtKind};
use crate::diag::{Diagnostic, DiagnosticCode};
use crate::effects::analyze_effects_with_calls;
use crate::file_budget::{
    FileReadBudget, FileReadLimits, MAX_POC_FILE_BYTES, MAX_POC_TOTAL_READ_BYTES, ReadBudgetError,
};
use crate::file_journal::{FileEvent, FileJournal, FileOutcome, FileRecord, JournalError};
use crate::file_scope::{FileGrants, FileOperation, FileScope, RelativePath};
use crate::host::CapabilitySet;
use crate::intent::{Builtin, Effect};
use crate::resolve::{FunctionId, SlotId};
use crate::source::Span;
use crate::table::TableTarget;

const MAX_WRITE_BYTES: usize = 1024 * 1024;
const MAX_TOTAL_WRITE_BYTES: usize = 8 * 1024 * 1024;
const MAX_WRITE_ATTEMPTS: usize = 64;

/// A trusted snapshot entry, not an instruction to inspect the OS.
#[derive(Clone, Copy)]
pub enum FileFixtureEntry<'a> {
    Directory,
    File(&'a [u8]),
    Absent,
}

/// A relative virtual name and its explicitly known state.
#[derive(Clone, Copy)]
pub struct FileFixture<'a> {
    pub path: &'a str,
    pub entry: FileFixtureEntry<'a>,
}

/// Trusted, bounded in-memory fixture data and separate authority.
pub struct FileDryRunConfig<'a> {
    pub fixtures: &'a [FileFixture<'a>],
    pub grants: &'a FileGrants,
    pub ceiling: Option<&'a FileGrants>,
}

const MAX_FIXTURE_ENTRIES: usize = 128;

pub(crate) struct FileSimulation {
    grants: FileGrants,
    ceiling: Option<FileGrants>,
    // Public fixtures describe only explicitly known entries.
    directories: BTreeSet<String>,
    files: BTreeMap<String, Vec<u8>>,
    absent: BTreeSet<String>,
    closed_world: bool,
    missing_fixture: bool,
    read_budget: FileReadBudget,
    remaining_write_attempts: usize,
    remaining_write_bytes: usize,
    max_write_bytes: usize,
    journal: FileJournal,
}

fn error(code: DiagnosticCode, message: &str, span: Span) -> Diagnostic {
    Diagnostic::error(code, message, Some(span))
}

fn denied(span: Span) -> Diagnostic {
    error(
        DiagnosticCode::CapabilityDenied,
        "file target is not authorized",
        span,
    )
}

fn limit(span: Span) -> Diagnostic {
    error(
        DiagnosticCode::RuntimeLimit,
        "simulated file budget exceeded",
        span,
    )
}

fn known_failure(message: &str, span: Span) -> Diagnostic {
    error(DiagnosticCode::FileOperationFailed, message, span)
}

// Bounded conservative provenance: every assignment to a path slot in
// its frame must assign a text literal. This is not general taint tracking;
// a single ask/read/computed assignment disqualifies that slot everywhere.
const MAX_LITERAL_PATH_CHOICES: usize = 16;

#[derive(Clone)]
enum PathOrigin {
    Unset,
    Known(Rc<Vec<String>>),
    Dynamic,
}

impl PathOrigin {
    fn assign(&mut self, value: &CheckedExpr) {
        let CheckedExprKind::Text(raw) = &value.kind else {
            *self = Self::Dynamic;
            return;
        };
        match self {
            Self::Unset => *self = Self::Known(Rc::new(vec![raw.clone()])),
            Self::Known(paths) => {
                if paths.contains(raw) {
                    return;
                }
                if paths.len() >= MAX_LITERAL_PATH_CHOICES {
                    *self = Self::Dynamic;
                } else {
                    Rc::make_mut(paths).push(raw.clone());
                }
            }
            Self::Dynamic => {}
        }
    }
}

// Slot IDs are frame-relative. Never combine origins of slots with the
// same index in different functions. Parameters and iteration variables
// have external or computed provenance in this first proof.
fn frame_origins(statements: &[CheckedStmt], count: usize, parameters: usize) -> Vec<PathOrigin> {
    let mut slots = vec![PathOrigin::Unset; count];
    for slot in slots.iter_mut().take(parameters) {
        *slot = PathOrigin::Dynamic;
    }
    collect_origins(statements, &mut slots);
    slots
}

fn origin_mut(slots: &mut [PathOrigin], slot: SlotId) -> Option<&mut PathOrigin> {
    slots.get_mut(slot.index())
}

fn collect_origins(statements: &[CheckedStmt], slots: &mut [PathOrigin]) {
    for statement in statements {
        match &statement.kind {
            // Model projections are intentionally not literal-path proofs in this
            // checkpoint. A field read cannot broaden the existing file policy.
            CheckedStmtKind::NominalWrapperBinding(binding) => {
                if let Some(origin) = origin_mut(slots, binding.slot) {
                    *origin = PathOrigin::Dynamic;
                }
            }
            CheckedStmtKind::WrapperBinding(binding) => {
                if let Some(origin) = origin_mut(slots, binding.flag) {
                    *origin = PathOrigin::Dynamic;
                }
                if let Some((slot, _)) = &binding.payload
                    && let Some(origin) = origin_mut(slots, *slot)
                {
                    *origin = PathOrigin::Dynamic;
                }
            }
            CheckedStmtKind::ModelBinding(binding) => {
                if let Some(origin) = origin_mut(slots, binding.slot) {
                    *origin = PathOrigin::Dynamic;
                }
            }
            CheckedStmtKind::ModelValueBinding(binding) => {
                if let Some(origin) = origin_mut(slots, binding.slot) {
                    *origin = PathOrigin::Dynamic;
                }
            }
            CheckedStmtKind::ModelListBinding(binding) => {
                if let Some(origin) = origin_mut(slots, binding.slot) {
                    *origin = PathOrigin::Dynamic;
                }
            }
            CheckedStmtKind::Assignment { slot, value, .. } => {
                if let Some(origin) = origin_mut(slots, *slot) {
                    origin.assign(value);
                }
            }
            CheckedStmtKind::Ask { slot, .. }
            | CheckedStmtKind::IndexAssignment { slot, .. }
            | CheckedStmtKind::ListAction { slot, .. } => {
                if let Some(origin) = origin_mut(slots, *slot) {
                    *origin = PathOrigin::Dynamic;
                }
            }
            CheckedStmtKind::For { slot, body, .. } => {
                if let Some(origin) = origin_mut(slots, *slot) {
                    *origin = PathOrigin::Dynamic;
                }
                collect_origins(body, slots);
            }
            CheckedStmtKind::If {
                branches,
                else_body,
            } => {
                for (_, body) in branches {
                    collect_origins(body, slots);
                }
                if let Some(body) = else_body {
                    collect_origins(body, slots);
                }
            }
            CheckedStmtKind::Call(_) | CheckedStmtKind::Return(_) => {}
        }
    }
}

fn target_argument(
    callee: Builtin,
    args: &[CheckedExpr],
    span: Span,
) -> Result<(FileOperation, &CheckedExpr), Diagnostic> {
    match (callee, args) {
        (Builtin::Read, [path]) => Ok((FileOperation::Read, path)),
        (Builtin::Save, [_, path]) => Ok((FileOperation::WriteNew, path)),
        _ => Err(error(
            DiagnosticCode::InternalError,
            "invalid file call",
            span,
        )),
    }
}

fn target_choices(arg: &CheckedExpr, slots: &[PathOrigin]) -> Result<Rc<Vec<String>>, Diagnostic> {
    match &arg.kind {
        CheckedExprKind::Text(path) => Ok(Rc::new(vec![path.clone()])),
        CheckedExprKind::Variable(slot) => match slots.get(slot.index()) {
            Some(PathOrigin::Known(paths)) => Ok(Rc::clone(paths)),
            _ => Err(error(
                DiagnosticCode::CapabilityDenied,
                "file path variable must have bounded literal-only assignments",
                arg.span,
            )),
        },
        _ => Err(error(
            DiagnosticCode::CapabilityDenied,
            "computed file targets are not supported in the initial file model",
            arg.span,
        )),
    }
}

// The private preflight proof is local to a single execution and records
// exact candidate values for each checked call site. Rc shares candidate
// sets across uses of a variable instead of duplicating text per call.
struct Site {
    span: Span,
    operation: FileOperation,
    target: TableTarget,
    paths: Rc<Vec<String>>,
}

#[derive(Default)]
pub(crate) struct FileTargetPlan {
    sites: BTreeMap<(usize, usize), Site>,
}

impl FileTargetPlan {
    fn insert(
        &mut self,
        operation: FileOperation,
        span: Span,
        target: TableTarget,
        paths: Rc<Vec<String>>,
    ) -> Result<(), Diagnostic> {
        let key = (span.start_byte(), span.end_byte());
        if let Some(site) = self.sites.get(&key) {
            // The effect traversal can revisit a function on a stronger route.
            if site.span != span
                || site.operation != operation
                || site.target != target
                || site.paths != paths
            {
                return Err(error(
                    DiagnosticCode::InternalError,
                    "inconsistent file target plan",
                    span,
                ));
            }
        } else {
            self.sites.insert(
                key,
                Site {
                    span,
                    operation,
                    target,
                    paths,
                },
            );
        }
        Ok(())
    }

    pub(crate) fn authorize_xlsx(&self, raw: &str, span: Span) -> Result<(), Diagnostic> {
        self.authorize(FileOperation::Read, raw, span)?;
        if raw.ends_with(".xlsx")
            && self
                .sites
                .get(&(span.start_byte(), span.end_byte()))
                .is_some_and(|site| {
                    matches!(
                        site.target,
                        TableTarget::ReadXlsx | TableTarget::InspectDefault
                    )
                })
        {
            Ok(())
        } else {
            Err(denied(span))
        }
    }

    pub(crate) fn authorize(
        &self,
        operation: FileOperation,
        raw: &str,
        span: Span,
    ) -> Result<(), Diagnostic> {
        if self
            .sites
            .get(&(span.start_byte(), span.end_byte()))
            .is_some_and(|site| {
                site.span == span
                    && site.operation == operation
                    && site.paths.iter().any(|candidate| candidate == raw)
            })
        {
            Ok(())
        } else {
            Err(denied(span))
        }
    }
}

pub(crate) fn authorize(
    grants: &FileGrants,
    ceiling: Option<&FileGrants>,
    operation: FileOperation,
    raw: &str,
    span: Span,
) -> Result<RelativePath, Diagnostic> {
    let path = RelativePath::parse(raw).map_err(|_| denied(span))?;
    if !FileScope::new(grants, ceiling).contains(operation, &path) {
        return Err(denied(span));
    }
    Ok(path)
}

/// Check every potential call site before admitting any script effect.
pub(crate) fn preflight_file_targets(
    program: &CheckedProgram,
    capabilities: CapabilitySet,
    grants: &FileGrants,
    ceiling: Option<&FileGrants>,
    allow_xlsx: bool,
) -> Result<FileTargetPlan, Diagnostic> {
    preflight_file_targets_inner(program, capabilities, grants, ceiling, allow_xlsx, false)
}

pub(crate) fn preflight_file_targets_inner(
    program: &CheckedProgram,
    capabilities: CapabilitySet,
    grants: &FileGrants,
    ceiling: Option<&FileGrants>,
    allow_xlsx: bool,
    allow_ai_replay: bool,
) -> Result<FileTargetPlan, Diagnostic> {
    // AI authority is never a file or console grant. Deny even an unselected
    // branch before a virtual read/write or console output.
    if !allow_ai_replay && let Some(span) = program.ai_span() {
        return Err(error(
            DiagnosticCode::CapabilityDenied,
            "AI replay requires explicit authorization",
            span,
        ));
    }
    let top = frame_origins(program.statements(), program.slot_types().len(), 0);
    let functions: Vec<_> = program
        .functions()
        .iter()
        .map(|function| {
            frame_origins(
                function.statements(),
                function.slot_types().len(),
                function.parameter_types().len(),
            )
        })
        .collect();
    let mut plan = FileTargetPlan::default();
    // Cache successful checks of an immutable choice set per frame,
    // slot, operation and format constraint. Repeated sites still receive separate proof.
    let mut validated_slots = BTreeSet::new();
    let requirements = analyze_effects_with_calls(
        program,
        |frame: Option<FunctionId>, callee, args, span, target| {
            if callee
                .spec()
                .effects
                .iter()
                .any(|effect| matches!(effect, Effect::FileRead | Effect::FileWriteNew))
            {
                let slots = match frame {
                    None => top.as_slice(),
                    Some(id) => functions
                        .get(id.index())
                        .ok_or_else(|| {
                            error(
                                DiagnosticCode::InternalError,
                                "missing path origin frame",
                                span,
                            )
                        })?
                        .as_slice(),
                };
                if target == TableTarget::ReadXlsx && !allow_xlsx {
                    return Err(error(
                        DiagnosticCode::CapabilityDenied,
                        "XLSX execution requires a binary-capable file session",
                        span,
                    ));
                }
                let (operation, arg) = target_argument(callee, args, span)?;
                let choices = target_choices(arg, slots)?;
                let needs_validation = match &arg.kind {
                    CheckedExprKind::Variable(slot) => validated_slots.insert((
                        frame.map(FunctionId::index),
                        slot.index(),
                        operation == FileOperation::WriteNew,
                        target,
                    )),
                    _ => true,
                };
                if needs_validation {
                    for raw in choices.iter() {
                        authorize(grants, ceiling, operation, raw, span)?;
                        // Auto inspection may use a legacy text-only port if
                        // every proven candidate is CSV/JSON. Any XLSX candidate,
                        // even in an unselected branch, needs binary support.
                        if target == TableTarget::InspectDefault
                            && raw.ends_with(".xlsx")
                            && !allow_xlsx
                        {
                            return Err(error(
                                DiagnosticCode::CapabilityDenied,
                                "XLSX execution requires a binary-capable file session",
                                span,
                            ));
                        }
                        if !target.accepts(raw) {
                            return Err(error(
                                DiagnosticCode::CapabilityDenied,
                                match target {
                                    TableTarget::ReadDefault => {
                                        "table read target must end in .csv or .json"
                                    }
                                    TableTarget::ReadWithSeparator => {
                                        "separator: is supported only for .csv table reads"
                                    }
                                    TableTarget::ReadXlsx => {
                                        "sheet: requires a .xlsx table read target"
                                    }
                                    TableTarget::InspectDefault => {
                                        "inspect target must end in .csv, .json or .xlsx"
                                    }
                                    TableTarget::Write => {
                                        "table save targets must end in .csv or .json"
                                    }
                                    TableTarget::Untyped => "invalid file target",
                                },
                                span,
                            ));
                        }
                    }
                }
                plan.insert(operation, span, target, choices)?;
            }
            Ok(())
        },
    )?;
    for requirement in requirements {
        if matches!(
            requirement.effect,
            Effect::ConsoleRead | Effect::ConsoleWrite
        ) && !capabilities.allows(requirement.effect)
        {
            return Err(error(
                DiagnosticCode::CapabilityDenied,
                "console effect is not authorized",
                requirement.origin,
            ));
        }
    }
    Ok(plan)
}

fn read_budget_error(failure: ReadBudgetError, span: Span) -> Diagnostic {
    match failure {
        ReadBudgetError::InvalidReadReport => error(
            DiagnosticCode::InternalError,
            "invalid simulated read accounting",
            span,
        ),
        ReadBudgetError::AttemptsExhausted
        | ReadBudgetError::BytesExhausted
        | ReadBudgetError::FileTooLarge => limit(span),
    }
}

fn journal_error(failure: JournalError, span: Span) -> Diagnostic {
    match failure {
        JournalError::Limit => limit(span),
        JournalError::Pending | JournalError::Uncertain | JournalError::Invalid => error(
            DiagnosticCode::InternalError,
            "simulated file journal cannot admit operation",
            span,
        ),
    }
}

fn fixture_error(code: DiagnosticCode, message: &str) -> Diagnostic {
    Diagnostic::error(code, message, None)
}

fn unknown_fixture(span: Span) -> Diagnostic {
    error(
        DiagnosticCode::DryRunIncomplete,
        "missing simulated file fixture",
        span,
    )
}

// An explicitly absent or non-directory ancestor makes its descendants
// unavailable, even if the exact child was not supplied as a fixture.
fn unavailable_ancestor(
    path: &str,
    absent: &BTreeSet<String>,
    files: &BTreeMap<String, Vec<u8>>,
) -> bool {
    let mut current = path;
    while let Some((parent, _)) = current.rsplit_once('/') {
        if absent.contains(parent) || files.contains_key(parent) {
            return true;
        }
        current = parent;
    }
    false
}

impl FileSimulation {
    pub(crate) fn from_fixtures(config: FileDryRunConfig<'_>) -> Result<Self, Diagnostic> {
        if config.fixtures.len() > MAX_FIXTURE_ENTRIES {
            return Err(fixture_error(
                DiagnosticCode::RuntimeLimit,
                "too many simulated file fixtures",
            ));
        }

        let invalid = || {
            fixture_error(
                DiagnosticCode::InvalidArgument,
                "invalid simulated file fixture",
            )
        };
        let too_large = || {
            fixture_error(
                DiagnosticCode::RuntimeLimit,
                "simulated file fixture budget exceeded",
            )
        };
        let mut directories = BTreeSet::new();
        let mut files = BTreeMap::new();
        let mut absent = BTreeSet::new();
        let mut names = BTreeSet::new();
        let mut remaining = MAX_POC_TOTAL_READ_BYTES;

        for fixture in config.fixtures {
            let path = RelativePath::parse(fixture.path).map_err(|_| invalid())?;
            let name = path.as_str();
            if !names.insert(name.to_owned()) {
                return Err(invalid());
            }
            match fixture.entry {
                FileFixtureEntry::Directory => {
                    directories.insert(name.to_owned());
                }
                FileFixtureEntry::Absent => {
                    absent.insert(name.to_owned());
                }
                FileFixtureEntry::File(bytes) => {
                    if bytes.len() > MAX_POC_FILE_BYTES {
                        return Err(too_large());
                    }
                    remaining = remaining.checked_sub(bytes.len()).ok_or_else(too_large)?;
                    let mut copy = Vec::new();
                    copy.try_reserve_exact(bytes.len())
                        .map_err(|_| too_large())?;
                    copy.extend_from_slice(bytes);
                    files.insert(name.to_owned(), copy);
                }
            }
        }

        // Validate topology after collecting all entries; fixture order
        // is irrelevant. Root is implicit; every other parent is explicit.
        for name in &names {
            if let Some((parent, _)) = name.rsplit_once('/')
                && !directories.contains(parent)
            {
                return Err(invalid());
            }
        }

        Ok(Self {
            grants: config.grants.clone(),
            ceiling: config.ceiling.cloned(),
            directories,
            files,
            absent,
            closed_world: false,
            missing_fixture: false,
            read_budget: FileReadBudget::new(FileReadLimits::default()),
            remaining_write_attempts: MAX_WRITE_ATTEMPTS,
            remaining_write_bytes: MAX_TOTAL_WRITE_BYTES,
            max_write_bytes: MAX_WRITE_BYTES,
            journal: FileJournal::default(),
        })
    }

    pub(crate) fn records(&self) -> &[FileRecord] {
        self.journal.records()
    }

    pub(crate) fn missing_fixture(&self) -> bool {
        self.missing_fixture
    }

    pub(crate) fn preflight(
        &self,
        program: &CheckedProgram,
        capabilities: CapabilitySet,
    ) -> Result<FileTargetPlan, Diagnostic> {
        preflight_file_targets(
            program,
            capabilities,
            &self.grants,
            self.ceiling.as_ref(),
            true,
        )
    }

    pub(crate) fn preflight_with_ai(
        &self,
        program: &CheckedProgram,
        capabilities: CapabilitySet,
    ) -> Result<FileTargetPlan, Diagnostic> {
        preflight_file_targets_inner(
            program,
            capabilities,
            &self.grants,
            self.ceiling.as_ref(),
            true,
            true,
        )
    }

    fn record<T>(
        &mut self,
        operation: FileOperation,
        span: Span,
        perform: impl FnOnce(&mut Self) -> Result<T, Diagnostic>,
    ) -> Result<T, Diagnostic> {
        let event = self
            .journal
            .begin(operation)
            .map_err(|e| journal_error(e, span))?;
        let FileEvent::Begin { id, .. } = event else {
            return Err(error(
                DiagnosticCode::InternalError,
                "invalid journal begin",
                span,
            ));
        };
        let result = perform(self);
        let outcome = match &result {
            Ok(_) => FileOutcome::Confirmed,
            Err(failure) if failure.code == DiagnosticCode::CapabilityDenied => FileOutcome::Denied,
            Err(failure)
                if matches!(
                    failure.code,
                    DiagnosticCode::InternalError | DiagnosticCode::DryRunIncomplete
                ) =>
            {
                FileOutcome::Unknown
            }
            Err(_) => FileOutcome::FailedKnown,
        };
        self.journal
            .finish(id, outcome)
            .map_err(|e| journal_error(e, span))?;
        result
    }

    pub(crate) fn read(
        &mut self,
        path: &str,
        max_bytes: usize,
        span: Span,
    ) -> Result<String, Diagnostic> {
        self.read_payload(path, max_bytes, span, |bytes| {
            let text = std::str::from_utf8(bytes)
                .map_err(|_| known_failure("simulated file is not valid UTF-8", span))?;
            let mut result = String::new();
            result
                .try_reserve_exact(text.len())
                .map_err(|_| limit(span))?;
            result.push_str(text);
            Ok(result)
        })
    }

    pub(crate) fn read_binary_fixture(
        &mut self,
        path: &str,
        max_bytes: usize,
        span: Span,
    ) -> Result<Vec<u8>, Diagnostic> {
        self.read_payload(path, max_bytes, span, |bytes| {
            let mut result = Vec::new();
            result
                .try_reserve_exact(bytes.len())
                .map_err(|_| limit(span))?;
            result.extend_from_slice(bytes);
            Ok(result)
        })
    }

    fn read_payload<T>(
        &mut self,
        path: &str,
        max_bytes: usize,
        span: Span,
        materialize: impl FnOnce(&[u8]) -> Result<T, Diagnostic>,
    ) -> Result<T, Diagnostic> {
        self.record(FileOperation::Read, span, |state| {
            let mut attempt = state
                .read_budget
                .begin(max_bytes)
                .map_err(|e| read_budget_error(e, span))?;
            let path = authorize(
                &state.grants,
                state.ceiling.as_ref(),
                FileOperation::Read,
                path,
                span,
            )?;
            let name = path.as_str();
            let Some(bytes) = state.files.get(name) else {
                if state.closed_world
                    || state.absent.contains(name)
                    || state.directories.contains(name)
                    || unavailable_ancestor(name, &state.absent, &state.files)
                {
                    return Err(known_failure("simulated file is unavailable", span));
                }
                state.missing_fixture = true;
                return Err(unknown_fixture(span));
            };

            // Model bounded Read plus an EOF/overflow probe, accounting for
            // bytes actually observed. Do not clone before checking quotas.
            let capacity = attempt.next_capacity(usize::MAX);
            let count = bytes.len().min(capacity);
            attempt
                .record_read(count, capacity)
                .map_err(|e| read_budget_error(e, span))?;
            if count != 0 {
                let capacity = attempt.next_capacity(1);
                attempt
                    .record_read(0, capacity)
                    .map_err(|e| read_budget_error(e, span))?;
            }
            materialize(bytes)
        })
    }

    pub(crate) fn save(&mut self, path: &str, text: String, span: Span) -> Result<(), Diagnostic> {
        self.record(FileOperation::WriteNew, span, |state| {
            state.remaining_write_attempts = state
                .remaining_write_attempts
                .checked_sub(1)
                .ok_or_else(|| limit(span))?;
            let path = authorize(
                &state.grants,
                state.ceiling.as_ref(),
                FileOperation::WriteNew,
                path,
                span,
            )?;
            let path = path.as_str();
            if text.len() > state.max_write_bytes {
                return Err(limit(span));
            }
            // Reserve admitted payload even when the destination conflicts.
            state.remaining_write_bytes = state
                .remaining_write_bytes
                .checked_sub(text.len())
                .ok_or_else(|| limit(span))?;
            let (parent, _) = path.rsplit_once('/').ok_or_else(|| denied(span))?;
            if !state.directories.contains(parent) {
                if state.closed_world
                    || state.absent.contains(parent)
                    || state.files.contains_key(parent)
                    || unavailable_ancestor(parent, &state.absent, &state.files)
                {
                    return Err(known_failure(
                        "simulated destination directory is unavailable",
                        span,
                    ));
                }
                state.missing_fixture = true;
                return Err(unknown_fixture(span));
            }
            if state.directories.contains(path) || state.files.contains_key(path) {
                return Err(known_failure("simulated destination already exists", span));
            }
            if !state.closed_world && !state.absent.contains(path) {
                state.missing_fixture = true;
                return Err(unknown_fixture(span));
            }
            state.absent.remove(path);
            // This is an in-memory insertion, not an OS write or a claim of
            // atomic persistence. Move the payload rather than clone it.
            state.files.insert(path.to_owned(), text.into_bytes());
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::interpreter::run_program_with_simulated_files;
    use crate::{
        FileId, InputError, RuntimeHost, RuntimeLimits, SourceFile, check_program, lower_program,
        parse_program, resolve_program,
    };

    #[derive(Default)]
    struct FakeConsole {
        output: String,
        reads: usize,
    }

    impl RuntimeHost for FakeConsole {
        fn emit_output(&mut self, text: &str) -> Result<(), String> {
            self.output.push_str(text);
            Ok(())
        }

        fn read_input(&mut self, _: usize) -> Result<Option<Vec<u8>>, InputError> {
            self.reads += 1;
            Ok(Some(b"entrada/a.txt".to_vec()))
        }
    }

    fn grant(operation: FileOperation, root: &str) -> FileGrants {
        let mut grants = FileGrants::default();
        grants
            .grant_directory(operation, RelativePath::parse(root).unwrap())
            .unwrap();
        grants
    }

    fn simulation() -> FileSimulation {
        let mut grants = grant(FileOperation::Read, "entrada");
        grants
            .grant_directory(
                FileOperation::WriteNew,
                RelativePath::parse("saida").unwrap(),
            )
            .unwrap();
        FileSimulation {
            grants,
            ceiling: None,
            directories: ["entrada", "entrada/sub", "saida", "saida/sub"]
                .into_iter()
                .map(String::from)
                .collect(),
            files: [
                ("entrada/a.txt".to_string(), "Olá\r\n".as_bytes().to_vec()),
                ("entrada/sub/b.txt".to_string(), b"b".to_vec()),
            ]
            .into_iter()
            .collect(),
            absent: BTreeSet::new(),
            closed_world: true,
            missing_fixture: false,
            read_budget: FileReadBudget::new(FileReadLimits::default()),
            remaining_write_attempts: MAX_WRITE_ATTEMPTS,
            remaining_write_bytes: MAX_TOTAL_WRITE_BYTES,
            max_write_bytes: MAX_WRITE_BYTES,
            journal: FileJournal::default(),
        }
    }

    fn checked(text: &str) -> CheckedProgram {
        let source =
            SourceFile::from_bytes(FileId::new(1), "sim.abs".into(), text.as_bytes().to_vec())
                .unwrap();
        check_program(resolve_program(lower_program(parse_program(&source).unwrap())).unwrap())
            .unwrap()
    }

    fn run(
        text: &str,
        files: &mut FileSimulation,
        console: &mut FakeConsole,
        limits: RuntimeLimits,
        capabilities: CapabilitySet,
    ) -> Result<(), Diagnostic> {
        run_program_with_simulated_files(&checked(text), console, limits, capabilities, files)
    }

    fn execute(text: &str, files: &mut FileSimulation) -> Result<(), Diagnostic> {
        run(
            text,
            files,
            &mut FakeConsole::default(),
            RuntimeLimits::default(),
            CapabilitySet::console(),
        )
    }

    fn rejected_before_effects(text: &str, files: &mut FileSimulation) {
        let mut console = FakeConsole::default();
        let error = run(
            text,
            files,
            &mut console,
            RuntimeLimits::default(),
            CapabilitySet::console(),
        )
        .unwrap_err();
        assert_eq!(error.code, DiagnosticCode::CapabilityDenied);
        assert!(console.output.is_empty());
        assert_eq!(console.reads, 0);
        assert!(files.journal.records().is_empty());
        assert_eq!(files.files.len(), 2);
        assert_eq!(files.read_budget.remaining_attempts(), 64);
    }

    #[test]
    fn model_projections_do_not_grant_file_targets_and_initializers_are_preflighted() {
        let mut files = simulation();
        rejected_before_effects(
            "model Entrada:\n    text caminho\nEntrada e:\n    caminho: \"entrada/a.txt\"\nshow \"before\"\nx = read e.caminho",
            &mut files,
        );
        rejected_before_effects(
            "model Entrada:\n    text conteudo\nshow \"before\"\nEntrada e:\n    conteudo: read \"outside/private.txt\"",
            &mut files,
        );
    }

    #[test]
    fn executes_named_and_regular_forms_through_the_checked_interpreter() {
        let mut files = simulation();
        let mut console = FakeConsole::default();
        run(
            "read conteudo from: \"entrada/a.txt\"\nsave conteudo + \"fim\" to: \"saida/a.txt\"\nsave(read(\"entrada/a.txt\"), \"saida/b.txt\")\nshow conteudo",
            &mut files, &mut console, RuntimeLimits::default(), CapabilitySet::console(),
        ).unwrap();
        assert_eq!(
            files.files["saida/a.txt"].as_slice(),
            "Olá\r\nfim".as_bytes()
        );
        assert_eq!(files.files["saida/b.txt"].as_slice(), "Olá\r\n".as_bytes());
        assert_eq!(console.output, "Olá\r\n\n");
        let records = files.journal.records();
        assert_eq!(records.len(), 4);
        assert!(
            records
                .iter()
                .all(|r| r.outcome == Some(FileOutcome::Confirmed))
        );
        assert_eq!(
            records.iter().map(|r| r.operation).collect::<Vec<_>>(),
            [
                FileOperation::Read,
                FileOperation::WriteNew,
                FileOperation::Read,
                FileOperation::WriteNew,
            ]
        );
    }

    #[test]
    fn accepts_external_data_as_payload_but_not_as_authority() {
        let mut files = simulation();
        let mut console = FakeConsole::default();
        run(
            "ask conteudo\nsave conteudo to: \"saida/a.txt\"",
            &mut files,
            &mut console,
            RuntimeLimits::default(),
            CapabilitySet::console(),
        )
        .unwrap();
        assert_eq!(console.reads, 1);
        assert_eq!(files.files["saida/a.txt"].as_slice(), b"entrada/a.txt");
    }

    #[test]
    fn empty_and_exact_limit_files_are_not_truncated_or_modified() {
        let mut files = simulation();
        files.files.insert("entrada/empty.txt".into(), Vec::new());
        files.read_budget = FileReadBudget::new(FileReadLimits {
            max_file_bytes: "Olá\r\n".len(),
            max_total_read_bytes: "Olá\r\n".len() + 1,
            max_attempts: 2,
        });
        execute(
            "a = read \"entrada/a.txt\"\nsave a to: \"saida/a.txt\"\nb = read \"entrada/empty.txt\"\nsave b to: \"saida/empty.txt\"",
            &mut files,
        ).unwrap();
        assert_eq!(files.files["saida/a.txt"].as_slice(), "Olá\r\n".as_bytes());
        assert!(files.files["saida/empty.txt"].is_empty());
        assert_eq!(files.read_budget.remaining_bytes(), 1);
    }

    #[test]
    fn preflight_rejects_each_potential_site_not_only_one_per_effect() {
        let mut files = simulation();
        rejected_before_effects(
            "show \"before\"\na = read \"entrada/a.txt\"\nif false:\n    b = read \"outside/private.txt\"",
            &mut files,
        );
    }

    #[test]
    fn preflight_follows_calls_but_does_not_visit_unused_functions() {
        let mut files = simulation();
        rejected_before_effects(
            "fn load() -> text:\n    read(\"outside/private.txt\")\nshow \"before\"\nshow load()",
            &mut files,
        );
        execute("fn load() -> text:\n    read(\"outside/private.txt\")\nsave \"ok\" to: \"saida/a.txt\"", &mut files).unwrap();
        assert_eq!(files.files["saida/a.txt"].as_slice(), b"ok");
    }

    #[test]
    fn rejects_imported_and_computed_file_targets_before_input_or_output() {
        for text in [
            "show \"before\"\nask caminho\nshow read(caminho)",
            "caminho = read \"entrada/a.txt\"\nshow read(caminho)",
            "show read(\"entrada/\" + \"a.txt\")",
            "p = \"a.txt\"\nshow read(\"entrada/{p}\")",
            "ask caminho\nsave \"x\" to: caminho",
        ] {
            rejected_before_effects(text, &mut simulation());
        }
    }

    #[test]
    fn read_binding_reuses_snapshot_until_explicit_reread() {
        let mut files = simulation();
        let mut console = FakeConsole::default();
        run(
            "read dados from: \"entrada/a.txt\"\nshow dados\nshow dados\nread dados from: \"entrada/sub/b.txt\"\nshow dados",
            &mut files, &mut console, RuntimeLimits::default(), CapabilitySet::console(),
        ).unwrap();
        assert_eq!(console.output, "Olá\r\n\nOlá\r\n\nb\n");
        assert_eq!(files.journal.records().len(), 2);
        assert!(
            files
                .journal
                .records()
                .iter()
                .all(|r| r.operation == FileOperation::Read)
        );
    }

    #[test]
    fn failed_reread_stops_without_later_output_or_write() {
        let mut files = simulation();
        let mut console = FakeConsole::default();
        let failure = run(
            "read dados from: \"entrada/a.txt\"\nsave dados to: \"saida/first.txt\"\nread dados from: \"entrada/missing.txt\"\nshow dados\nsave dados to: \"saida/later.txt\"",
            &mut files, &mut console, RuntimeLimits::default(), CapabilitySet::console(),
        ).unwrap_err();
        assert_eq!(failure.code, DiagnosticCode::FileOperationFailed);
        assert!(console.output.is_empty());
        assert_eq!(
            files.files["saida/first.txt"].as_slice(),
            "Olá\r\n".as_bytes()
        );
        assert!(!files.files.contains_key("saida/later.txt"));
        assert_eq!(files.journal.records().len(), 3);
        assert_eq!(
            files.journal.records()[2].outcome,
            Some(FileOutcome::FailedKnown)
        );
    }

    #[test]
    fn supports_literal_path_variables_for_read_and_save() {
        let mut files = simulation();
        execute(
            "origem = \"entrada/a.txt\"\ndestino = \"saida/a.txt\"\nread dados from: origem\nsave dados to: destino",
            &mut files,
        ).unwrap();
        assert_eq!(files.files["saida/a.txt"].as_slice(), "Olá\r\n".as_bytes());
        assert_eq!(files.journal.records().len(), 2);
    }

    #[test]
    fn supports_bounded_literal_reassignments_and_checks_all_branches() {
        let mut files = simulation();
        execute(
            "origem = \"entrada/a.txt\"\nread dados from: origem\norigem = \"entrada/sub/b.txt\"\nread dados from: origem\nsave dados to: \"saida/a.txt\"",
            &mut files,
        ).unwrap();
        assert_eq!(files.files["saida/a.txt"].as_slice(), b"b");
        rejected_before_effects(
            "origem = \"entrada/a.txt\"\nif false:\n    origem = \"outside/private.txt\"\nread dados from: origem",
            &mut simulation(),
        );
    }

    #[test]
    fn does_not_treat_imported_or_copied_variables_as_literal_path_authority() {
        for text in [
            "origem = \"entrada/a.txt\"\nif false:\n    ask origem\nread dados from: origem",
            "read origem from: \"entrada/a.txt\"\nread dados from: origem",
            "a = \"entrada/a.txt\"\nb = a\nread dados from: b",
            "for origem in [\"entrada/a.txt\"]:\n    read dados from: origem",
            "fn fetch(text origem) -> text:\n    read dados from: origem\n    dados\nshow fetch(\"entrada/a.txt\")",
        ] {
            rejected_before_effects(text, &mut simulation());
        }
    }

    #[test]
    fn distinguishes_frame_relative_path_slots() {
        let mut files = simulation();
        execute(
            "fn fetch() -> text:\n    origem = \"entrada/sub/b.txt\"\n    read dados from: origem\n    dados\norigem = \"unused\"\nsave fetch() to: \"saida/a.txt\"",
            &mut files,
        ).unwrap();
        assert_eq!(files.files["saida/a.txt"].as_slice(), b"b");
        rejected_before_effects(
            "fn fetch() -> text:\n    origem = \"outside/x.txt\"\n    read dados from: origem\n    dados\norigem = \"entrada/a.txt\"\nshow fetch()",
            &mut simulation(),
        );
    }

    #[test]
    fn rejects_a_path_slot_with_too_many_possible_literals() {
        let mut text = String::new();
        for index in 0..=MAX_LITERAL_PATH_CHOICES {
            use std::fmt::Write as _;
            writeln!(text, "origem = \"entrada/{index}.txt\"").unwrap();
        }
        text.push_str("read dados from: origem");
        rejected_before_effects(&text, &mut simulation());
    }

    #[test]
    fn plan_refuses_unproved_targets_and_wrong_operations() {
        let files = simulation();
        let program = checked("origem = \"entrada/a.txt\"\nread dados from: origem");
        let plan = files.preflight(&program, CapabilitySet::console()).unwrap();
        let CheckedStmtKind::Assignment { value, .. } = &program.statements()[1].kind else {
            panic!("assignment");
        };
        assert!(
            plan.authorize(FileOperation::Read, "entrada/a.txt", value.span)
                .is_ok()
        );
        assert_eq!(
            plan.authorize(FileOperation::Read, "entrada/sub/b.txt", value.span)
                .unwrap_err()
                .code,
            DiagnosticCode::CapabilityDenied
        );
        assert_eq!(
            plan.authorize(FileOperation::WriteNew, "entrada/a.txt", value.span)
                .unwrap_err()
                .code,
            DiagnosticCode::CapabilityDenied
        );
    }

    #[test]
    fn read_and_write_grants_are_independent_and_policy_only_restricts() {
        let mut files = simulation();
        files.grants = grant(FileOperation::Read, "entrada");
        rejected_before_effects("save \"x\" to: \"entrada/new.txt\"", &mut files);
        files.grants = grant(FileOperation::WriteNew, "saida");
        rejected_before_effects("show read(\"saida/new.txt\")", &mut files);
        let mut files = simulation();
        files.ceiling = Some(grant(FileOperation::Read, "entrada/sub"));
        rejected_before_effects("show read(\"entrada/a.txt\")", &mut files);
        execute("a = read \"entrada/sub/b.txt\"", &mut files).unwrap();
        assert_eq!(files.journal.records().len(), 1);
    }

    #[test]
    fn rejects_invalid_relative_paths_and_prefix_confusion() {
        for path in [
            "../entrada/a.txt",
            "/entrada/a.txt",
            "C:/entrada/a.txt",
            "entrada/../a.txt",
            "entrada_extra/a.txt",
            "entrada/CON.txt",
        ] {
            rejected_before_effects(&format!("show read(\"{path}\")"), &mut simulation());
        }
    }

    #[test]
    fn missing_console_grant_stops_before_any_simulated_file_operation() {
        let mut files = simulation();
        let mut console = FakeConsole::default();
        let error = run(
            "save \"x\" to: \"saida/a.txt\"\nshow \"after\"",
            &mut files,
            &mut console,
            RuntimeLimits::default(),
            CapabilitySet::none(),
        )
        .unwrap_err();
        assert_eq!(error.code, DiagnosticCode::CapabilityDenied);
        assert!(console.output.is_empty());
        assert!(files.journal.records().is_empty());
    }

    #[test]
    fn preserves_existing_file_and_stops_on_conflict() {
        let mut files = simulation();
        let failure = execute(
            "save \"original\" to: \"saida/a.txt\"\nsave \"replacement\" to: \"saida/a.txt\"\nsave \"after\" to: \"saida/b.txt\"",
            &mut files,
        ).unwrap_err();
        assert_eq!(failure.code, DiagnosticCode::FileOperationFailed);
        assert_eq!(files.files["saida/a.txt"].as_slice(), b"original");
        assert!(!files.files.contains_key("saida/b.txt"));
        assert_eq!(
            files.journal.records()[1].outcome,
            Some(FileOutcome::FailedKnown)
        );
        assert_eq!(files.remaining_write_bytes, MAX_TOTAL_WRITE_BYTES - 8 - 11);
    }

    #[test]
    fn refuses_missing_directories_and_directory_targets() {
        for target in ["saida/missing/file.txt", "saida/sub"] {
            let mut files = simulation();
            let failure = execute(&format!("save \"x\" to: \"{target}\""), &mut files).unwrap_err();
            assert_eq!(failure.code, DiagnosticCode::FileOperationFailed);
            assert_eq!(files.files.len(), 2);
            assert_eq!(files.directories.len(), 4);
        }
    }

    #[test]
    fn missing_and_invalid_utf8_files_fail_without_exposing_path_or_payload() {
        for (path, fixture) in [
            ("entrada/secret.txt", None),
            ("entrada/secret.txt", Some(vec![0xff])),
        ] {
            let mut files = simulation();
            if let Some(bytes) = fixture {
                files.files.insert(path.to_string(), bytes);
            }
            let failure = execute(&format!("a = read \"{path}\""), &mut files).unwrap_err();
            assert_eq!(failure.code, DiagnosticCode::FileOperationFailed);
            assert!(!failure.message.contains("secret"));
            assert_eq!(
                files.journal.records()[0].outcome,
                Some(FileOutcome::FailedKnown)
            );
        }
    }

    #[test]
    fn read_budget_charges_probe_and_prevents_writing_partial_payload() {
        let mut files = simulation();
        files.read_budget = FileReadBudget::new(FileReadLimits {
            max_file_bytes: 2,
            max_total_read_bytes: 3,
            max_attempts: 2,
        });
        let failure = execute(
            "save read(\"entrada/a.txt\") to: \"saida/a.txt\"",
            &mut files,
        )
        .unwrap_err();
        assert_eq!(failure.code, DiagnosticCode::RuntimeLimit);
        assert_eq!(files.read_budget.remaining_bytes(), 0);
        assert_eq!(files.journal.records().len(), 1);
        assert!(!files.files.contains_key("saida/a.txt"));
    }

    #[test]
    fn read_and_write_attempt_limits_are_cumulative() {
        let mut files = simulation();
        files.read_budget = FileReadBudget::new(FileReadLimits {
            max_file_bytes: 10,
            max_total_read_bytes: 100,
            max_attempts: 1,
        });
        let failure = execute(
            "a = read \"entrada/a.txt\"\na = read \"entrada/a.txt\"",
            &mut files,
        )
        .unwrap_err();
        assert_eq!(failure.code, DiagnosticCode::RuntimeLimit);
        let mut files = simulation();
        files.remaining_write_attempts = 1;
        let failure = execute(
            "save \"a\" to: \"saida/a.txt\"\nsave \"b\" to: \"saida/b.txt\"",
            &mut files,
        )
        .unwrap_err();
        assert_eq!(failure.code, DiagnosticCode::RuntimeLimit);
        assert_eq!(files.files["saida/a.txt"].as_slice(), b"a");
        assert!(!files.files.contains_key("saida/b.txt"));
    }

    #[test]
    fn write_payload_budgets_are_enforced_before_insertion() {
        let mut files = simulation();
        files.max_write_bytes = 2;
        let failure = execute("save \"Olá\" to: \"saida/a.txt\"", &mut files).unwrap_err();
        assert_eq!(failure.code, DiagnosticCode::RuntimeLimit);
        assert_eq!(files.files.len(), 2);
        let mut files = simulation();
        files.remaining_write_bytes = 3;
        let failure = execute(
            "save \"ab\" to: \"saida/a.txt\"\nsave \"cd\" to: \"saida/b.txt\"",
            &mut files,
        )
        .unwrap_err();
        assert_eq!(failure.code, DiagnosticCode::RuntimeLimit);
        assert_eq!(files.remaining_write_bytes, 1);
        assert!(!files.files.contains_key("saida/b.txt"));
    }

    #[test]
    fn read_result_cannot_exceed_remaining_evaluator_text_budget() {
        let mut files = simulation();
        let limits = RuntimeLimits {
            max_total_text_bytes: "entrada/a.txt".len() + 1,
            ..RuntimeLimits::default()
        };
        let failure = run(
            "a = read \"entrada/a.txt\"",
            &mut files,
            &mut FakeConsole::default(),
            limits,
            CapabilitySet::console(),
        )
        .unwrap_err();
        assert_eq!(failure.code, DiagnosticCode::RuntimeLimit);
        assert_eq!(
            files.journal.records()[0].outcome,
            Some(FileOutcome::FailedKnown)
        );
    }

    #[test]
    fn skips_unselected_file_operations_but_checks_their_authority() {
        let mut files = simulation();
        execute(
            "if false:\n    a = read \"entrada/missing.txt\"\n    save a to: \"saida/a.txt\"",
            &mut files,
        )
        .unwrap();
        assert!(files.journal.records().is_empty());
        assert_eq!(files.read_budget.remaining_attempts(), 64);
    }

    #[test]
    fn simulator_rechecks_scope_at_runtime_without_preflight() {
        let mut files = simulation();
        let program = checked("a = read \"entrada/a.txt\"");
        use crate::checker::CheckedStmtKind;
        let CheckedStmtKind::Assignment { value, .. } = &program.statements()[0].kind else {
            panic!("assignment")
        };
        let failure = files
            .read("outside/private.txt", 100, value.span)
            .unwrap_err();
        assert_eq!(failure.code, DiagnosticCode::CapabilityDenied);
        assert_eq!(
            files.journal.records()[0].outcome,
            Some(FileOutcome::Denied)
        );
        assert_eq!(files.read_budget.remaining_attempts(), 63);
    }

    #[test]
    fn journal_refuses_new_effect_before_charging_or_inserting() {
        let mut files = simulation();
        files.journal = FileJournal::with_limit(1);
        let failure = execute(
            "a = read \"entrada/a.txt\"\nsave a to: \"saida/a.txt\"",
            &mut files,
        )
        .unwrap_err();
        assert_eq!(failure.code, DiagnosticCode::RuntimeLimit);
        assert_eq!(files.journal.records().len(), 1);
        assert_eq!(files.remaining_write_attempts, MAX_WRITE_ATTEMPTS);
        assert!(!files.files.contains_key("saida/a.txt"));
    }

    #[test]
    fn normal_entry_point_still_denies_files_before_execution_in_test_build() {
        let mut console = FakeConsole::default();
        let failure = crate::run_program(
            &checked("show \"before\"\na = read \"entrada/a.txt\""),
            &mut console,
            RuntimeLimits::default(),
        )
        .unwrap_err();
        assert_eq!(failure.code, DiagnosticCode::CapabilityDenied);
        assert!(console.output.is_empty());
    }
}
