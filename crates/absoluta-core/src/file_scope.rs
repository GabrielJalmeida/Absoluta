//! Pure, portable lexical scope decisions for future filesystem adapters.
//!
//! No filesystem is opened here. WithinScope means only that a validated
//! relative name is within the requested lexical ceiling. It is not a
//! guarantee about the identity of an opened file or directory, and must
//! never be used alone to authorize OS I/O.

pub const MAX_PATH_BYTES: usize = 4096;
pub const MAX_PATH_COMPONENT_BYTES: usize = 255;
pub const MAX_PATH_COMPONENTS: usize = 64;
pub const MAX_FILE_GRANTS: usize = 64;
/// Internal publication namespace, inaccessible to both script reads and writes.
pub const RESERVED_STAGE_PREFIX: &str = ".absoluta-poc-stage-";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathError {
    Empty,
    Absolute,
    TooLong,
    TooManyComponents,
    InvalidComponent,
    ReservedName,
}

/// A nonempty relative path, normalized only by treating slash and
/// backslash as separators. No dot resolution, case folding, Unicode
/// normalization, environment expansion or URL decoding is performed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelativePath {
    normalized: String,
}

impl RelativePath {
    pub fn parse(input: &str) -> Result<Self, PathError> {
        if input.is_empty() {
            return Err(PathError::Empty);
        }
        if input.len() > MAX_PATH_BYTES {
            return Err(PathError::TooLong);
        }
        if input.starts_with('/') || input.starts_with('\\') {
            return Err(PathError::Absolute);
        }

        // Reject Windows drive-relative and drive-absolute forms even on
        // Linux, along with ADS/URI colon syntax.
        for (index, component) in input.split(['/', '\\']).enumerate() {
            if index >= MAX_PATH_COMPONENTS {
                return Err(PathError::TooManyComponents);
            }
            validate_component(component)?;
        }

        Ok(Self {
            normalized: input.replace('\\', "/"),
        })
    }

    pub fn as_str(&self) -> &str {
        &self.normalized
    }

    /// These names, not the original input and not a joined raw OS path,
    /// are the components a future handle-relative adapter must consume.
    pub fn components(&self) -> impl Iterator<Item = &str> {
        self.normalized.split('/')
    }

    fn strict_descendant_of(&self, root: &Self) -> bool {
        // A prefix alone is not enough: "entrada_extra" is not inside
        // "entrada". Separator normalization already happened at parse.
        self.normalized
            .strip_prefix(root.normalized.as_str())
            .is_some_and(|suffix| suffix.starts_with('/'))
    }

    fn overlaps_directory(&self, other: &Self) -> bool {
        self == other || self.strict_descendant_of(other) || other.strict_descendant_of(self)
    }

    fn can_have_child(&self) -> bool {
        // At least a separator and one byte are needed for a file name.
        self.normalized.len() <= MAX_PATH_BYTES - 2
            && self.components().count() < MAX_PATH_COMPONENTS
    }
}

fn validate_component(component: &str) -> Result<(), PathError> {
    if component.is_empty()
        || component == "."
        || component == ".."
        || component.starts_with(' ')
        || component.ends_with([' ', '.'])
    {
        return Err(PathError::InvalidComponent);
    }
    if component.len() > MAX_PATH_COMPONENT_BYTES {
        return Err(PathError::TooLong);
    }
    if component.chars().any(|character| {
        character.is_control()
            || matches!(
                character,
                ':' | '*' | '?' | '"' | '<' | '>' | '|' | '~'
                    | '\u{061c}' | '\u{200e}' | '\u{200f}'
                    | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
            )
    }) {
        return Err(PathError::InvalidComponent);
    }

    if component
        .get(..RESERVED_STAGE_PREFIX.len())
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case(RESERVED_STAGE_PREFIX))
    {
        return Err(PathError::ReservedName);
    }

    // Device names remain reserved when followed by extensions and use
    // case-insensitive matching. Reject common superscript digit forms,
    // legacy console devices and padded stems as well.
    let stem = component
        .split('.')
        .next()
        .unwrap_or(component)
        .trim_end_matches(' ')
        .to_ascii_uppercase();
    if matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$" | "CLOCK$"
    ) || stem
        .strip_prefix("COM")
        .or_else(|| stem.strip_prefix("LPT"))
        .is_some_and(|suffix| {
            matches!(
                suffix,
                "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
    {
        return Err(PathError::ReservedName);
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileOperation {
    Read,
    WriteNew,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GrantError {
    TooManyRoots,
    RootCannotContainFile,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct DirectoryGrant {
    operation: FileOperation,
    root: RelativePath,
}

/// Intended for trusted host configuration only. The empty set grants
/// nothing. Repeated identical roots are idempotent and the number of
/// unique entries is bounded. Read and WriteNew never imply each other.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct FileGrants {
    entries: Vec<DirectoryGrant>,
}

impl FileGrants {
    pub fn grant_directory(
        &mut self,
        operation: FileOperation,
        root: RelativePath,
    ) -> Result<(), GrantError> {
        if !root.can_have_child() {
            return Err(GrantError::RootCannotContainFile);
        }
        let entry = DirectoryGrant { operation, root };
        if self.entries.contains(&entry) {
            return Ok(());
        }
        if self.entries.len() >= MAX_FILE_GRANTS {
            return Err(GrantError::TooManyRoots);
        }
        self.entries.push(entry);
        Ok(())
    }

    fn contains(&self, operation: FileOperation, target: &RelativePath) -> bool {
        self.entries
            .iter()
            .any(|entry| entry.operation == operation && target.strict_descendant_of(&entry.root))
    }

    fn overlaps(&self, operation: FileOperation, ceiling: Option<&Self>) -> bool {
        self.entries
            .iter()
            .filter(|entry| entry.operation == operation)
            .any(|entry| {
                ceiling.is_none_or(|ceiling| {
                    ceiling.entries.iter().any(|other| {
                        other.operation == operation && entry.root.overlaps_directory(&other.root)
                    })
                })
            })
    }
}

/// Whether static analysis knows the precise validated target, or must
/// wait for a runtime value. Dynamic never means wildcard permission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileTarget<'a> {
    Known(&'a RelativePath),
    Dynamic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScopeDecision {
    /// Lexical scope match ONLY; adapter still has to enforce real object identity.
    WithinScope,
    /// Potentially eligible; validate the concrete path and handle at runtime.
    NeedsConcreteTarget,
    Denied,
}

/// Intersection of explicit directory grants and an optional policy ceiling.
/// None means no additional policy restriction, not an automatic grant.
/// Some(empty) denies all. Neither a static decision nor this struct
/// carries an OS handle or grants permission to bypass adapter checks.
pub struct FileScope<'a> {
    grants: &'a FileGrants,
    ceiling: Option<&'a FileGrants>,
}

impl<'a> FileScope<'a> {
    pub fn new(grants: &'a FileGrants, ceiling: Option<&'a FileGrants>) -> Self {
        Self { grants, ceiling }
    }

    pub fn contains(&self, operation: FileOperation, target: &RelativePath) -> bool {
        self.grants.contains(operation, target)
            && self
                .ceiling
                .is_none_or(|ceiling| ceiling.contains(operation, target))
    }

    /// Concrete lexical directory roots of the grant/ceiling intersection.
    /// Each overlapping pair contributes the more restrictive directory.
    /// This is configuration data for a host; it conveys no OS authority.
    /// Order is deterministic, duplicates removed, nested roots preserved.
    /// At most twice MAX_FILE_GRANTS distinct names are possible, because
    /// every result is one of the input roots.
    pub fn effective_directories(&self, operation: FileOperation) -> Vec<&RelativePath> {
        let mut roots = Vec::new();
        for grant in self
            .grants
            .entries
            .iter()
            .filter(|entry| entry.operation == operation)
        {
            match self.ceiling {
                None => roots.push(&grant.root),
                Some(ceiling) => {
                    for limit in ceiling
                        .entries
                        .iter()
                        .filter(|entry| entry.operation == operation)
                    {
                        if grant.root == limit.root || grant.root.strict_descendant_of(&limit.root)
                        {
                            roots.push(&grant.root);
                        } else if limit.root.strict_descendant_of(&grant.root) {
                            roots.push(&limit.root);
                        }
                    }
                }
            }
        }
        roots.sort_unstable_by(|left, right| left.as_str().cmp(right.as_str()));
        roots.dedup();
        roots
    }

    pub fn preflight(&self, operation: FileOperation, target: FileTarget<'_>) -> ScopeDecision {
        match target {
            FileTarget::Known(path) if self.contains(operation, path) => ScopeDecision::WithinScope,
            FileTarget::Dynamic if self.grants.overlaps(operation, self.ceiling) => {
                ScopeDecision::NeedsConcreteTarget
            }
            FileTarget::Known(_) | FileTarget::Dynamic => ScopeDecision::Denied,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(text: &str) -> RelativePath {
        RelativePath::parse(text).unwrap()
    }

    fn grants(operation: FileOperation, root: &str) -> FileGrants {
        let mut grants = FileGrants::default();
        grants.grant_directory(operation, path(root)).unwrap();
        grants
    }

    #[test]
    fn effective_directories_pin_the_narrower_root_of_each_overlap() {
        let mut requested = grants(FileOperation::Read, "entrada");
        requested
            .grant_directory(FileOperation::Read, path("outros/sub"))
            .unwrap();
        requested
            .grant_directory(FileOperation::Read, path("disjunto"))
            .unwrap();
        let mut ceiling = grants(FileOperation::Read, "entrada/sub");
        ceiling
            .grant_directory(FileOperation::Read, path("outros"))
            .unwrap();
        let scope = FileScope::new(&requested, Some(&ceiling));
        let roots = scope.effective_directories(FileOperation::Read);
        assert_eq!(
            roots
                .into_iter()
                .map(RelativePath::as_str)
                .collect::<Vec<_>>(),
            ["entrada/sub", "outros/sub"]
        );
    }

    #[test]
    fn effective_directories_distinguish_no_ceiling_from_empty_and_operations() {
        let mut requested = grants(FileOperation::Read, "entrada");
        requested
            .grant_directory(FileOperation::WriteNew, path("saida"))
            .unwrap();
        let empty = FileGrants::default();
        let scope = FileScope::new(&requested, None);
        assert_eq!(
            scope.effective_directories(FileOperation::Read),
            [&path("entrada")]
        );
        assert_eq!(
            scope.effective_directories(FileOperation::WriteNew),
            [&path("saida")]
        );
        assert!(
            FileScope::new(&requested, Some(&empty))
                .effective_directories(FileOperation::Read)
                .is_empty()
        );
        let write_only = grants(FileOperation::WriteNew, "entrada");
        assert!(
            FileScope::new(&requested, Some(&write_only))
                .effective_directories(FileOperation::Read)
                .is_empty()
        );
    }

    #[test]
    fn effective_directories_are_sorted_unique_and_preserve_nested_roots() {
        let mut requested = grants(FileOperation::Read, "entrada/sub");
        requested
            .grant_directory(FileOperation::Read, path("entrada"))
            .unwrap();
        let mut ceiling = grants(FileOperation::Read, "entrada");
        ceiling
            .grant_directory(FileOperation::Read, path("entrada/sub"))
            .unwrap();
        let scope = FileScope::new(&requested, Some(&ceiling));
        assert_eq!(
            scope.effective_directories(FileOperation::Read),
            [&path("entrada"), &path("entrada/sub")]
        );
    }

    #[test]
    fn effective_directories_match_lexical_authorization_on_path_matrix() {
        let mut requested = grants(FileOperation::Read, "entrada");
        requested
            .grant_directory(FileOperation::Read, path("outros/sub"))
            .unwrap();
        requested
            .grant_directory(FileOperation::WriteNew, path("saida"))
            .unwrap();
        let mut ceiling = grants(FileOperation::Read, "entrada/sub");
        ceiling
            .grant_directory(FileOperation::Read, path("outros"))
            .unwrap();
        ceiling
            .grant_directory(FileOperation::WriteNew, path("saida/final"))
            .unwrap();
        let empty = FileGrants::default();
        for limit in [None, Some(&ceiling), Some(&empty)] {
            let scope = FileScope::new(&requested, limit);
            for operation in [FileOperation::Read, FileOperation::WriteNew] {
                let roots = scope.effective_directories(operation);
                for root in [
                    "entrada",
                    "entrada/sub",
                    "entrada/sub_extra",
                    "outros",
                    "outros/sub",
                    "saida",
                    "saida/final",
                    "fora",
                ] {
                    for suffix in ["", "/dados.txt", "/sub/dados.txt"] {
                        let target = path(&format!("{root}{suffix}"));
                        let by_roots = roots.iter().any(|root| target.strict_descendant_of(root));
                        assert_eq!(scope.contains(operation, &target), by_roots, "{target:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn accepts_portable_relative_paths_with_unicode_and_spaces() {
        let validated = path("entrada/dados São Paulo.csv");
        assert_eq!(validated.as_str(), "entrada/dados São Paulo.csv");
        assert_eq!(
            validated.components().collect::<Vec<_>>(),
            ["entrada", "dados São Paulo.csv"]
        );
        assert_eq!(
            path("entrada\\sub/dados.csv"),
            path("entrada/sub/dados.csv")
        );
        assert_eq!(
            path(".relatorios/2026.csv").as_str(),
            ".relatorios/2026.csv"
        );
    }

    #[test]
    fn rejects_absolute_drive_relative_unc_and_device_paths() {
        for invalid in [
            "/etc/passwd",
            "\\Windows\\system.ini",
            "C:/dados.csv",
            "c:\\dados.csv",
            "C:dados.csv",
            "//server/share/dados.csv",
            "\\\\server\\share\\dados.csv",
            "\\\\?\\C:\\dados.csv",
            "\\\\.\\NUL",
            "//?/GLOBALROOT/Device",
        ] {
            assert!(RelativePath::parse(invalid).is_err(), "{invalid}");
        }
    }

    #[test]
    fn rejects_traversal_instead_of_normalizing_it() {
        for invalid in [
            "",
            ".",
            "..",
            "./entrada",
            "../dados.csv",
            "entrada/../segredo.csv",
            "entrada\\..\\segredo.csv",
            "entrada/./dados.csv",
            "entrada//dados.csv",
            "entrada/",
            "entrada\\",
            "entrada/\\dados.csv",
        ] {
            assert!(RelativePath::parse(invalid).is_err(), "{invalid}");
        }
    }

    #[test]
    fn rejects_ambiguous_windows_names_and_unsafe_characters() {
        for invalid in [
            "entrada/ficheiro:fluxo",
            "entrada/*.csv",
            "entrada/?.csv",
            "entrada/a|b",
            "entrada/a<b",
            "entrada/a>b",
            "entrada/a\"b",
            "entrada/a.csv.",
            "entrada/a.csv ",
            "entrada/ nome.csv",
            "entrada/NOME~1.CSV",
            "entrada/a\u{0000}b",
            "entrada/a\nb",
            "entrada/a\u{202e}b",
        ] {
            assert!(RelativePath::parse(invalid).is_err(), "{invalid:?}");
        }
    }

    #[test]
    fn rejects_reserved_device_names_with_extensions_and_case_variants() {
        for invalid in [
            "CON",
            "nul.csv",
            "entrada/PRN.txt",
            "entrada/aux.TXT",
            "entrada/COM1.csv",
            "entrada/lpt9.dat",
            "entrada/LPT².csv",
            "entrada/com¹.txt",
            "entrada/COM³",
            "entrada/CONIN$.txt",
            "entrada/CONOUT$",
            "entrada/CLOCK$",
            "entrada/NUL .csv",
        ] {
            assert_eq!(
                RelativePath::parse(invalid),
                Err(PathError::ReservedName),
                "{invalid}"
            );
        }
        for valid in [
            "conjunto.csv",
            "entrada/com10.csv",
            "entrada/lpt.csv",
            "entrada/normal.txt",
        ] {
            assert!(RelativePath::parse(valid).is_ok());
        }
    }

    #[test]
    fn rejects_internal_staging_namespace_for_all_grants_and_targets() {
        for path in [
            ".absoluta-poc-stage-0001",
            "entrada/.ABSOLUTA-POC-STAGE-temp",
            "entrada/.Absoluta-Poc-Stage-dir/file.txt",
        ] {
            assert_eq!(RelativePath::parse(path), Err(PathError::ReservedName));
        }
        assert!(RelativePath::parse("entrada/stage-report.txt").is_ok());
    }

    #[test]
    fn bounds_path_length_component_length_and_component_count() {
        assert!(RelativePath::parse(&"a".repeat(MAX_PATH_COMPONENT_BYTES)).is_ok());
        assert_eq!(
            RelativePath::parse(&"a".repeat(MAX_PATH_COMPONENT_BYTES + 1)),
            Err(PathError::TooLong)
        );
        assert_eq!(
            RelativePath::parse(&"a".repeat(MAX_PATH_BYTES + 1)),
            Err(PathError::TooLong)
        );
        let deep = vec!["x"; MAX_PATH_COMPONENTS].join("/");
        assert!(RelativePath::parse(&deep).is_ok());
        assert_eq!(
            RelativePath::parse(&format!("{deep}/x")),
            Err(PathError::TooManyComponents)
        );
        // The cap is in UTF-8 bytes, not character count.
        assert_eq!(
            RelativePath::parse(&"é".repeat(128)),
            Err(PathError::TooLong)
        );
    }

    #[test]
    fn rejects_unusable_grant_roots_at_depth_limit() {
        let deep = vec!["x"; MAX_PATH_COMPONENTS].join("/");
        let mut grants = FileGrants::default();
        assert_eq!(
            grants.grant_directory(FileOperation::Read, path(&deep)),
            Err(GrantError::RootCannotContainFile)
        );
    }

    #[test]
    fn denies_by_default_even_with_permissive_policy_ceiling() {
        let empty = FileGrants::default();
        let ceiling = grants(FileOperation::Read, "entrada");
        let scope = FileScope::new(&empty, Some(&ceiling));
        assert_eq!(
            scope.preflight(
                FileOperation::Read,
                FileTarget::Known(&path("entrada/dados.csv"))
            ),
            ScopeDecision::Denied
        );
        assert_eq!(
            scope.preflight(FileOperation::Read, FileTarget::Dynamic),
            ScopeDecision::Denied
        );
    }

    #[test]
    fn grants_only_strict_descendants_and_not_similar_string_prefixes() {
        let granted = grants(FileOperation::Read, "entrada");
        let scope = FileScope::new(&granted, None);
        for valid in ["entrada/a.csv", "entrada/sub/b.csv", "entrada\\sub\\c.csv"] {
            assert!(scope.contains(FileOperation::Read, &path(valid)));
        }
        for invalid in [
            "entrada",
            "entrada2/a.csv",
            "entrada-extra/a.csv",
            "Entrada/a.csv",
            "x/entrada/a.csv",
        ] {
            assert!(!scope.contains(FileOperation::Read, &path(invalid)));
        }
    }

    #[test]
    fn read_and_write_new_never_imply_each_other() {
        let mut granted = grants(FileOperation::Read, "entrada");
        granted
            .grant_directory(FileOperation::WriteNew, path("saida"))
            .unwrap();
        let scope = FileScope::new(&granted, None);
        assert!(scope.contains(FileOperation::Read, &path("entrada/a.csv")));
        assert!(!scope.contains(FileOperation::WriteNew, &path("entrada/a.csv")));
        assert!(scope.contains(FileOperation::WriteNew, &path("saida/a.csv")));
        assert!(!scope.contains(FileOperation::Read, &path("saida/a.csv")));
    }

    #[test]
    fn intersects_narrower_and_broader_directory_ceilings() {
        let broad = grants(FileOperation::Read, "entrada");
        let narrow = grants(FileOperation::Read, "entrada/2026");
        for scope in [
            FileScope::new(&broad, Some(&narrow)),
            FileScope::new(&narrow, Some(&broad)),
        ] {
            assert!(scope.contains(FileOperation::Read, &path("entrada/2026/a.csv")));
            assert!(!scope.contains(FileOperation::Read, &path("entrada/2025/a.csv")));
            assert!(!scope.contains(FileOperation::Read, &path("entrada/2026")));
        }
    }

    #[test]
    fn empty_or_disjoint_ceiling_removes_scope_even_for_dynamic_targets() {
        let granted = grants(FileOperation::Read, "entrada");
        let empty = FileGrants::default();
        let disjoint = grants(FileOperation::Read, "entrada_extra");
        let wrong_action = grants(FileOperation::WriteNew, "entrada");
        for ceiling in [&empty, &disjoint, &wrong_action] {
            let scope = FileScope::new(&granted, Some(ceiling));
            assert_eq!(
                scope.preflight(FileOperation::Read, FileTarget::Dynamic),
                ScopeDecision::Denied
            );
            assert_eq!(
                scope.preflight(
                    FileOperation::Read,
                    FileTarget::Known(&path("entrada/a.csv"))
                ),
                ScopeDecision::Denied
            );
        }
    }

    #[test]
    fn dynamic_target_requires_concrete_revalidation_and_does_not_grant_wildcard() {
        let granted = grants(FileOperation::Read, "entrada");
        let ceiling = grants(FileOperation::Read, "entrada/autorizado");
        let scope = FileScope::new(&granted, Some(&ceiling));
        assert_eq!(
            scope.preflight(FileOperation::Read, FileTarget::Dynamic),
            ScopeDecision::NeedsConcreteTarget
        );
        assert_eq!(
            scope.preflight(
                FileOperation::Read,
                FileTarget::Known(&path("entrada/autorizado/a.csv"))
            ),
            ScopeDecision::WithinScope
        );
        assert_eq!(
            scope.preflight(
                FileOperation::Read,
                FileTarget::Known(&path("entrada/outro/a.csv"))
            ),
            ScopeDecision::Denied
        );
        assert!(!scope.contains(FileOperation::WriteNew, &path("entrada/autorizado/a.csv")));
    }

    #[test]
    fn no_policy_never_converts_dynamic_target_to_confirmed_permission() {
        let granted = grants(FileOperation::Read, "entrada");
        let scope = FileScope::new(&granted, None);
        assert_eq!(
            scope.preflight(FileOperation::Read, FileTarget::Dynamic),
            ScopeDecision::NeedsConcreteTarget
        );
        assert_eq!(
            scope.preflight(FileOperation::WriteNew, FileTarget::Dynamic),
            ScopeDecision::Denied
        );
    }

    #[test]
    fn duplicate_grants_are_idempotent_and_distinct_roots_are_bounded() {
        let mut granted = FileGrants::default();
        for index in 0..MAX_FILE_GRANTS {
            granted
                .grant_directory(FileOperation::Read, path(&format!("dir{index}")))
                .unwrap();
        }
        granted
            .grant_directory(FileOperation::Read, path("dir0"))
            .unwrap();
        assert_eq!(
            granted.grant_directory(FileOperation::Read, path("extra")),
            Err(GrantError::TooManyRoots)
        );
        let scope = FileScope::new(&granted, None);
        assert!(scope.contains(FileOperation::Read, &path("dir0/a.csv")));
        assert!(!scope.contains(FileOperation::Read, &path("extra/a.csv")));
    }
}
