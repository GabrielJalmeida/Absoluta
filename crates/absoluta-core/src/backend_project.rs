//! Experimental local module graph over caller-supplied sources.
//! No filesystem discovery, network access, implicit execution, or stable ABI.

use crate::backend_compound::{CompoundBundle, CompoundInvokeError, CompoundReport, DataValue};
use crate::backend_control::InvocationControl;
use crate::resolve::{LinkModule, resolve_linked_modules};
use crate::{
    CheckedProgram, Diagnostic, MAX_SOURCE_BYTES, RuntimeLimits, SourceFile, StmtKind, check_program,
    lower_program, parse_program,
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
    InvalidName { module: usize },
    DuplicateName { module: usize },
    DuplicateSource { module: usize },
    ImportCount { module: usize },
    UnknownImport { module: usize },
    DuplicateImport { module: usize },
    Cycle,
    ExecutableTopLevel { module: usize },
    ExportCount { module: usize },
    UnknownExport { module: usize },
    InvalidExport { module: usize, error: CompoundInvokeError },
    Compile { module: usize, diagnostic: Diagnostic },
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
            module: diagnostic.primary_span
                .and_then(|span| sources.iter().position(|source| source.source.id() == span.file_id()))
                .unwrap_or(0),
            diagnostic,
        };
        let program = check_program(resolve_linked_modules(linked).map_err(compile_error)?)
            .map_err(compile_error)?;
        for (module, source) in sources.iter().enumerate() {
            for name in source.exports {
                let qualified = format!("{}.{}", source.name, name);
                let function = program.functions().iter()
                    .find(|function| function.name() == qualified)
                    .ok_or(ProjectError::UnknownExport { module })?;
                modules[module].exports.push(function.id().index());
            }
            let allowed: Vec<_> = modules[module].exports.iter()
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
        let caller = self.index(caller)?;
        let target = self.index(target)?;
        if caller != target && !self.modules[caller].imports.contains(&target) {
            return Err(ProjectError::NotImported);
        }
        let module = &self.modules[target];
        let allowed: Vec<_> = module
            .exports
            .iter()
            .map(|&index| &self.program.functions()[index])
            .collect();
        let qualified = format!("{}.{}", module.name, name);
        let function = allowed
            .iter()
            .copied()
            .find(|function| function.name() == qualified)
            .ok_or(ProjectError::NotExported)?;
        let bundle = CompoundBundle::new(&self.program, &allowed)
            .map_err(ProjectError::Invocation)?;
        let entry = bundle
            .entrypoint(function)
            .map_err(ProjectError::Invocation)?;
        Ok(bundle.invoke(&entry, arguments, limits, control))
    }
}
