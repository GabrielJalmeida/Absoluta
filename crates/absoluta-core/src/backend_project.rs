//! Experimental local module graph over caller-supplied sources.
//! No filesystem discovery, network access, implicit execution, or stable ABI.

use crate::backend_compound::{
    CompoundBundle, CompoundInvokeError, CompoundReport, DataError, DataReturn, DataValue,
    checkpoint,
};
use crate::backend_control::InvocationControl;
use crate::backend_domain::{
    AtomValue, DomainContract, DomainError, DomainInvokeError, DomainReport, DomainReturn,
    DomainValue,
};
use crate::resolve::{LinkModule, resolve_linked_modules};
use crate::{
    CheckedFunction, CheckedProgram, Diagnostic, FileId, MAX_SOURCE_BYTES, RuntimeLimits,
    SourceFile, StmtKind, check_program, lower_program, parse_program,
};

pub const MAX_MODULES: usize = 64;
pub const MAX_IMPORTS: usize = 32;
pub const MAX_EXPORTS: usize = 32;
pub const MAX_MODULE_NAME_BYTES: usize = 64;
pub const MAX_PROJECT_SOURCE_BYTES: usize = 4 * MAX_SOURCE_BYTES;

/// Inputs from a trusted project host; sources are already bounded by SourceFile.
/// The separate host allowlist must name public functions. Source visibility
/// alone does not grant a callable host entrypoint.
pub struct ModuleSource<'a> {
    pub name: &'a str,
    pub source: &'a SourceFile,
    pub exports: &'a [&'a str],
}

#[derive(Debug)]
pub enum ProjectError {
    ModuleCount,
    SourceBudget,
    SourceUnavailable {
        module: usize,
    },
    InvalidName {
        module: usize,
    },
    DuplicateName {
        module: usize,
    },
    DuplicateSource {
        module: usize,
    },
    ImportCount {
        module: usize,
    },
    UnknownImport {
        module: usize,
    },
    DuplicateImport {
        module: usize,
    },
    Cycle,
    ExecutableTopLevel {
        module: usize,
    },
    ExportCount {
        module: usize,
    },
    UnknownExport {
        module: usize,
    },
    InvalidExport {
        module: usize,
        error: CompoundInvokeError,
    },
    Compile {
        module: usize,
        diagnostic: Diagnostic,
    },
    UnknownModule,
    NotImported,
    NotExported,
    Invocation(CompoundInvokeError),
}

struct Module {
    name: String,
    imports: Vec<usize>,
    exports: Vec<usize>,
}

pub struct ModuleProject {
    modules: Vec<Module>,
    program: CheckedProgram,
}

fn valid_name(name: &str) -> bool {
    if name.len() > MAX_MODULE_NAME_BYTES {
        return false;
    }
    let mut bytes = name.bytes();
    bytes
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == b'_')
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        && name != "ai"
}

impl ModuleProject {
    /// Discover the reachable local project through a trusted, bounded source
    /// provider. Each request is a single validated identifier plus ".abs".
    /// The provider must enforce its own directory containment and read at
    /// most the supplied number of bytes (or fail). No script receives the
    /// provider or file authority. Only the root host allowlist is granted.
    pub fn load_with(
        root: &str,
        exports: &[&str],
        mut read: impl FnMut(&str, usize) -> Option<Vec<u8>>,
    ) -> Result<Self, ProjectError> {
        if !valid_name(root) {
            return Err(ProjectError::InvalidName { module: 0 });
        }
        if exports.len() > MAX_EXPORTS {
            return Err(ProjectError::ExportCount { module: 0 });
        }
        let mut names = vec![root.to_owned()];
        let mut files = Vec::new();
        let mut remaining = MAX_PROJECT_SOURCE_BYTES;
        while files.len() < names.len() {
            let module = files.len();
            let file_name = format!("{}.abs", names[module]);
            let limit = remaining.min(MAX_SOURCE_BYTES);
            let bytes =
                read(&file_name, limit).ok_or(ProjectError::SourceUnavailable { module })?;
            if bytes.len() > limit {
                return Err(ProjectError::SourceBudget);
            }
            remaining -= bytes.len();
            let source = SourceFile::from_bytes(FileId::new(module as u32 + 1), file_name, bytes)
                .map_err(|_| ProjectError::SourceUnavailable { module })?;
            let ast = parse_program(&source)
                .map_err(|diagnostic| ProjectError::Compile { module, diagnostic })?;
            let mut seen = Vec::new();
            for statement in ast.statements {
                if let StmtKind::Use(name) = statement.kind {
                    if seen.len() >= MAX_IMPORTS {
                        return Err(ProjectError::ImportCount { module });
                    }
                    if !valid_name(&name) {
                        return Err(ProjectError::InvalidName { module });
                    }
                    if seen.contains(&name) {
                        return Err(ProjectError::DuplicateImport { module });
                    }
                    seen.push(name.clone());
                    if names.contains(&name) {
                        continue;
                    }
                    if names
                        .iter()
                        .any(|existing| existing.eq_ignore_ascii_case(&name))
                    {
                        return Err(ProjectError::DuplicateName { module });
                    }
                    if names.len() >= MAX_MODULES {
                        return Err(ProjectError::ModuleCount);
                    }
                    names.push(name);
                }
            }
            files.push(source);
        }
        let sources: Vec<_> = names
            .iter()
            .zip(&files)
            .enumerate()
            .map(|(index, (name, source))| ModuleSource {
                name,
                source,
                exports: if index == 0 { exports } else { &[] },
            })
            .collect();
        Self::load(&sources)
    }

    pub fn load(sources: &[ModuleSource<'_>]) -> Result<Self, ProjectError> {
        if sources.is_empty() || sources.len() > MAX_MODULES {
            return Err(ProjectError::ModuleCount);
        }
        let mut total_bytes = 0usize;
        for (module, source) in sources.iter().enumerate() {
            total_bytes += source.source.len_bytes();
            if total_bytes > MAX_PROJECT_SOURCE_BYTES {
                return Err(ProjectError::SourceBudget);
            }
            if !valid_name(source.name) {
                return Err(ProjectError::InvalidName { module });
            }
            // Avoid platform-dependent same-name files.
            if sources[..module]
                .iter()
                .any(|previous| previous.name.eq_ignore_ascii_case(source.name))
            {
                return Err(ProjectError::DuplicateName { module });
            }
            if sources[..module]
                .iter()
                .any(|previous| previous.source.id() == source.source.id())
            {
                return Err(ProjectError::DuplicateSource { module });
            }
            if source.exports.len() > MAX_EXPORTS {
                return Err(ProjectError::ExportCount { module });
            }
        }

        let mut modules = Vec::with_capacity(sources.len());
        let mut linked = Vec::with_capacity(sources.len());
        for (module, source) in sources.iter().enumerate() {
            let compile_error = |diagnostic| ProjectError::Compile { module, diagnostic };
            let mut ast = parse_program(source.source).map_err(compile_error)?;
            let mut declarations = Vec::new();
            let mut imports = Vec::new();
            for statement in ast.statements {
                match &statement.kind {
                    StmtKind::Use(name) => {
                        if imports.len() >= MAX_IMPORTS {
                            return Err(ProjectError::ImportCount { module });
                        }
                        let imported = sources
                            .iter()
                            .position(|candidate| candidate.name == name)
                            .ok_or(ProjectError::UnknownImport { module })?;
                        if imports.contains(&imported) {
                            return Err(ProjectError::DuplicateImport { module });
                        }
                        imports.push(imported);
                    }
                    StmtKind::Function(_) | StmtKind::PublicFunction(_) | StmtKind::Model(_) => {
                        declarations.push(statement);
                    }
                    _ => return Err(ProjectError::ExecutableTopLevel { module }),
                }
            }
            ast.statements = declarations;
            for name in source.exports {
                if !ast.statements.iter().any(|statement| {
                    matches!(&statement.kind, StmtKind::PublicFunction(function) if function.name == *name)
                }) {
                    return Err(ProjectError::UnknownExport { module });
                }
            }
            linked.push(LinkModule {
                name: source.name.into(),
                imports: imports.clone(),
                program: lower_program(ast),
            });
            modules.push(Module {
                name: source.name.into(),
                imports,
                exports: Vec::new(),
            });
        }

        // Repeatedly remove leaves. The graph is small and bounded; no recursive DFS.
        let mut ready = vec![false; modules.len()];
        for _ in 0..modules.len() {
            let mut progressed = false;
            for (index, module) in modules.iter().enumerate() {
                if !ready[index] && module.imports.iter().all(|&dependency| ready[dependency]) {
                    ready[index] = true;
                    progressed = true;
                }
            }
            if !progressed {
                break;
            }
        }
        if ready.iter().any(|&value| !value) {
            return Err(ProjectError::Cycle);
        }
        let compile_error = |diagnostic: Diagnostic| ProjectError::Compile {
            module: diagnostic
                .primary_span
                .and_then(|span| {
                    sources
                        .iter()
                        .position(|source| source.source.id() == span.file_id())
                })
                .unwrap_or(0),
            diagnostic,
        };
        let program = check_program(resolve_linked_modules(linked).map_err(compile_error)?)
            .map_err(compile_error)?;
        for (module, source) in sources.iter().enumerate() {
            for name in source.exports {
                let qualified = format!("{}.{}", source.name, name);
                let function = program
                    .functions()
                    .iter()
                    .find(|function| function.name() == qualified)
                    .ok_or(ProjectError::UnknownExport { module })?;
                modules[module].exports.push(function.id().index());
            }
            let allowed: Vec<_> = modules[module]
                .exports
                .iter()
                .map(|&index| &program.functions()[index])
                .collect();
            CompoundBundle::new(&program, &allowed)
                .map_err(|error| ProjectError::InvalidExport { module, error })?;
        }
        Ok(Self { modules, program })
    }

    fn index(&self, name: &str) -> Result<usize, ProjectError> {
        self.modules
            .iter()
            .position(|module| module.name == name)
            .ok_or(ProjectError::UnknownModule)
    }

    pub fn imports(&self, name: &str) -> Result<impl Iterator<Item = &str>, ProjectError> {
        let module = &self.modules[self.index(name)?];
        Ok(module
            .imports
            .iter()
            .map(|&index| self.modules[index].name.as_str()))
    }

    fn authorized_export(
        &self,
        caller: &str,
        target: &str,
        name: &str,
    ) -> Result<(usize, &CheckedFunction), ProjectError> {
        let caller = self.index(caller)?;
        let target = self.index(target)?;
        if caller != target && !self.modules[caller].imports.contains(&target) {
            return Err(ProjectError::NotImported);
        }
        let module = &self.modules[target];
        let qualified = format!("{}.{}", module.name, name);
        let function = module
            .exports
            .iter()
            .map(|&index| &self.program.functions()[index])
            .find(|function| function.name() == qualified)
            .ok_or(ProjectError::NotExported)?;
        Ok((target, function))
    }

    /// Checked metadata, restricted to exactly the same host allowlist and
    /// direct imports as dispatch. Does not itself authorize execution.
    pub fn export_domain_contract(
        &self,
        caller: &str,
        target: &str,
        name: &str,
    ) -> Result<DomainContract<'_>, ProjectError> {
        let (_, function) = self.authorized_export(caller, target, name)?;
        DomainContract::from_checked(&self.program, function)
            .map_err(|error| ProjectError::Invocation(error.into()))
    }

    /// A trusted host can dispatch an explicitly exported checked scalar/list
    /// function from a direct dependency (or the caller itself). Does not
    /// implicitly forward dependencies or grant effects. Source calls use the
    /// already linked FunctionIds and public direct imports.
    pub fn invoke_export(
        &self,
        caller: &str,
        target: &str,
        name: &str,
        arguments: Vec<DataValue>,
        limits: RuntimeLimits,
        control: &InvocationControl,
    ) -> Result<CompoundReport, ProjectError> {
        let (target, function) = self.authorized_export(caller, target, name)?;
        let allowed: Vec<_> = self.modules[target]
            .exports
            .iter()
            .map(|&index| &self.program.functions()[index])
            .collect();
        let bundle =
            CompoundBundle::new(&self.program, &allowed).map_err(ProjectError::Invocation)?;
        let entry = bundle
            .entrypoint(function)
            .map_err(ProjectError::Invocation)?;
        Ok(bundle.invoke(&entry, arguments, limits, control))
    }

    /// Transitional domain dispatch for the currently checked scalar/list
    /// signatures. Never coerces a model or wrapper into a scalar. The existing
    /// compound evaluator remains the only execution path and revalidates its
    /// boundary and ledger. No public wire format is defined here.
    pub fn invoke_domain_export(
        &self,
        caller: &str,
        target: &str,
        name: &str,
        arguments: Vec<DomainValue<'_>>,
        limits: RuntimeLimits,
        control: &InvocationControl,
    ) -> Result<DomainReport<'_>, ProjectError> {
        let contract = self.export_domain_contract(caller, target, name)?;
        let prepare = || -> Result<Vec<DataValue>, DomainError> {
            contract.validate_arguments(&arguments, limits, control)?;
            let mut data = Vec::new();
            data.try_reserve_exact(arguments.len())
                .map_err(|_| DataError::Allocation)?;
            for (index, argument) in arguments.into_iter().enumerate() {
                checkpoint(control)?;
                let DomainValue::Atom(AtomValue::Data(value)) = argument else {
                    return Err(DomainError::PayloadType { index });
                };
                data.push(value);
            }
            checkpoint(control)?;
            Ok(data)
        };
        let arguments = match prepare() {
            Ok(arguments) => arguments,
            Err(error) => {
                return Ok(DomainReport {
                    outcome: Err(DomainInvokeError::Domain(error)),
                    usage: None,
                });
            }
        };
        let report = self.invoke_export(caller, target, name, arguments, limits, control)?;
        let outcome = report
            .outcome
            .map_err(DomainInvokeError::Compound)
            .and_then(|value| {
                let value = match value {
                    DataReturn::Unit => DomainReturn::Unit,
                    DataReturn::Value(value) => {
                        DomainReturn::Value(DomainValue::Atom(AtomValue::Data(value)))
                    }
                };
                contract
                    .validate_return(&value, limits, control)
                    .map_err(DomainInvokeError::Domain)?;
                Ok(value)
            });
        Ok(DomainReport {
            outcome,
            usage: report.usage,
        })
    }
}
