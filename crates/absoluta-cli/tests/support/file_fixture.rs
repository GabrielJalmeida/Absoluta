use super::*;

/// In the controlled fixtures, require a real, exactly spelled directory
/// entry, not a case-folded, short-name, or other implicit alias. This is
/// bounded host-side enumeration; the program never sees directory entries.
fn require_exact_entry(dir: &Dir, component: &str) -> Result<(), ReadFailure> {
    for entry in dir.entries()?.take(MAX_SCAN_ENTRIES) {
        if entry?.file_name().as_os_str() == OsStr::new(component) {
            return Ok(());
        }
    }
    Err(ReadFailure::Unavailable)
}

fn read_leaf(
    dir: &Dir,
    component: &str,
    device: u64,
    requested_max: usize,
) -> Result<String, ReadFailure> {
    // Reject initially visible special objects before opening. The
    // no-follow open and subsequent handle checks are still required.
    if !dir.symlink_metadata(component)?.is_file() {
        return Err(ReadFailure::UnsafeObject);
    }

    let mut options = OpenOptions::new();
    options.read(true).follow(FollowSymlinks::No);
    #[cfg(unix)]
    options.nonblock(true);

    // One relative component only. Never trust a multi-component path
    // passed to options.follow(No), which guards only its final component.
    let mut file = dir.open_with(component, &options)?.into_std();
    let before = handle_facts(&file)?;
    check_regular(&before, device)?;
    let max_bytes = requested_max.min(MAX_POC_READ_BYTES);
    if before.len > max_bytes as u64 {
        return Err(ReadFailure::Limit);
    }
    let bytes = read_bounded(&mut file, max_bytes)?;
    let after = handle_facts(&file)?;
    check_regular(&after, device)?;
    // Detect obvious changes during the read; this is not an atomic
    // snapshot and cannot detect every adversarial concurrent mutation.
    if before != after || after.len != bytes.len() as u64 {
        return Err(ReadFailure::UnsafeObject);
    }
    String::from_utf8(bytes).map_err(|_| ReadFailure::InvalidUtf8)
}

fn read_text_poc(
    root: &Dir,
    scope: &FileScope<'_>,
    name: &str,
    max_bytes: usize,
) -> Result<String, ReadFailure> {
    let target = RelativePath::parse(name).map_err(|_| ReadFailure::InvalidPath)?;
    if !scope.contains(FileOperation::Read, &target) {
        return Err(ReadFailure::Denied);
    }

    let device = verified_directory(root, None)?;
    let mut dir = root.try_clone()?;
    let mut parts = target.components();
    let mut component = parts.next().ok_or(ReadFailure::InvalidPath)?;
    for next_component in parts {
        require_exact_entry(&dir, component)?;
        if !dir.symlink_metadata(component)?.is_dir() {
            return Err(ReadFailure::UnsafeObject);
        }
        let next = dir.open_dir_nofollow(component)?;
        verified_directory(&next, Some(device))?;
        dir = next;
        component = next_component;
    }
    require_exact_entry(&dir, component)?;
    read_leaf(&dir, component, device, max_bytes)
}

// Only the trusted fixture setup uses ambient paths. All fixture files,
// including targets outside the granted root, remain inside this temporary
// directory, never the user's actual files or the repository.
pub(super) struct Fixture(pub(super) PathBuf);

impl Fixture {
    pub(super) fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let base =
            std::env::temp_dir().join(format!("absoluta-fs-poc-{}-{id}", std::process::id()));
        fs::create_dir(&base).unwrap();
        let fixture = Self(base);
        fs::create_dir_all(fixture.project().join("entrada/sub")).unwrap();
        fs::create_dir_all(fixture.project().join("entrada_extra")).unwrap();
        fs::create_dir_all(fixture.0.join("fora")).unwrap();
        fixture
    }

    pub(super) fn project(&self) -> PathBuf {
        self.0.join("projeto")
    }

    pub(super) fn root(&self) -> Dir {
        Dir::open_ambient_dir(self.project(), ambient_authority()).unwrap()
    }

    pub(super) fn write(&self, path: &str, content: impl AsRef<[u8]>) {
        fs::write(self.project().join(path), content).unwrap();
    }

    pub(super) fn external_file(&self) -> PathBuf {
        let file = self.0.join("fora/dados.txt");
        fs::write(&file, b"OUTSIDE_FIXTURE").unwrap();
        file
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub(super) fn grant(operation: FileOperation, name: &str) -> FileGrants {
    let mut grants = FileGrants::default();
    grants
        .grant_directory(operation, RelativePath::parse(name).unwrap())
        .unwrap();
    grants
}

fn read(fixture: &Fixture, name: &str, max: usize) -> Result<String, ReadFailure> {
    let grants = grant(FileOperation::Read, "entrada");
    read_text_poc(&fixture.root(), &FileScope::new(&grants, None), name, max)
}

#[test]
fn reads_exact_nested_unicode_names_with_either_separator() {
    let f = Fixture::new();
    f.write("entrada/sub/São Paulo.txt", "Olá\r\nAbsoluta!");
    for path in ["entrada/sub/São Paulo.txt", "entrada\\sub\\São Paulo.txt"] {
        assert_eq!(read(&f, path, 128).unwrap(), "Olá\r\nAbsoluta!");
    }
}

#[test]
fn denies_ungranted_paths_and_write_only_grants() {
    let f = Fixture::new();
    f.write("entrada/dados.txt", "inside");
    f.write("entrada_extra/dados.txt", "outside grant");
    assert_eq!(
        read(&f, "entrada_extra/dados.txt", 100),
        Err(ReadFailure::Denied)
    );
    assert_eq!(read(&f, "entrada", 100), Err(ReadFailure::Denied));
    let root = f.root();
    for grants in [
        FileGrants::default(),
        grant(FileOperation::WriteNew, "entrada"),
    ] {
        let scope = FileScope::new(&grants, None);
        assert_eq!(
            read_text_poc(&root, &scope, "entrada/dados.txt", 100),
            Err(ReadFailure::Denied)
        );
        assert_eq!(
            read_text_poc(&root, &scope, "entrada/absent.txt", 100),
            Err(ReadFailure::Denied)
        );
    }
}

#[test]
fn restrictive_ceiling_intersects_grant_before_access() {
    let f = Fixture::new();
    f.write("entrada/sub/dados.txt", "inside");
    f.write("entrada/dados.txt", "outside ceiling");
    let grants = grant(FileOperation::Read, "entrada");
    let ceiling = grant(FileOperation::Read, "entrada/sub");
    let scope = FileScope::new(&grants, Some(&ceiling));
    let root = f.root();
    assert_eq!(
        read_text_poc(&root, &scope, "entrada/sub/dados.txt", 100).unwrap(),
        "inside"
    );
    assert_eq!(
        read_text_poc(&root, &scope, "entrada/dados.txt", 100),
        Err(ReadFailure::Denied)
    );
}

#[test]
fn rejects_lexical_escapes_and_device_names() {
    let f = Fixture::new();
    for path in [
        "../fora/dados.txt",
        "entrada/../dados.txt",
        "/etc/passwd",
        "C:/dados.txt",
        "entrada/NUL.txt",
        "entrada/dados.txt:stream",
        "entrada//dados.txt",
    ] {
        assert_eq!(read(&f, path, 100), Err(ReadFailure::InvalidPath));
    }
}

#[test]
fn requires_exact_file_spelling_even_on_case_insensitive_filesystems() {
    let f = Fixture::new();
    f.write("entrada/dados.txt", "ok");
    assert_eq!(read(&f, "entrada/dados.txt", 100).unwrap(), "ok");
    assert_eq!(
        read(&f, "entrada/DADOS.txt", 100),
        Err(ReadFailure::Unavailable)
    );
}

#[test]
fn rejects_non_files_and_missing_targets() {
    let f = Fixture::new();
    assert_eq!(read(&f, "entrada/sub", 100), Err(ReadFailure::UnsafeObject));
    assert_eq!(
        read(&f, "entrada/missing.txt", 100),
        Err(ReadFailure::Unavailable)
    );
}

#[test]
fn enforces_exact_utf8_byte_limit_and_zero() {
    let f = Fixture::new();
    f.write("entrada/dados.txt", "é");
    f.write("entrada/vazio.txt", "");
    assert_eq!(read(&f, "entrada/dados.txt", 2).unwrap(), "é");
    assert_eq!(read(&f, "entrada/dados.txt", 1), Err(ReadFailure::Limit));
    assert_eq!(read(&f, "entrada/vazio.txt", 0).unwrap(), "");
    assert_eq!(read(&f, "entrada/dados.txt", 0), Err(ReadFailure::Limit));
}

#[test]
fn actual_byte_budget_probe_does_not_read_entire_overlong_stream() {
    let mut input = io::Cursor::new(b"abcdefgh");
    assert_eq!(read_bounded(&mut input, 3), Err(ReadFailure::Limit));
    assert_eq!(input.position(), 4);
    let mut exact = io::Cursor::new(b"abc");
    assert_eq!(read_bounded(&mut exact, 3).unwrap().as_slice(), b"abc");
    let mut over_cap = io::repeat(b'x');
    assert_eq!(
        read_bounded(&mut over_cap, usize::MAX),
        Err(ReadFailure::Limit)
    );
}

#[test]
fn validates_utf8_without_stripping_bom_or_line_endings() {
    let f = Fixture::new();
    f.write("entrada/invalid.txt", [0xff, 0xfe]);
    f.write("entrada/bom.txt", b"\xef\xbb\xbfdata\r\n");
    assert_eq!(
        read(&f, "entrada/invalid.txt", 100),
        Err(ReadFailure::InvalidUtf8)
    );
    assert_eq!(
        read(&f, "entrada/bom.txt", 100).unwrap(),
        "\u{feff}data\r\n"
    );
}

#[test]
fn rejects_hardlink_to_an_outside_fixture_before_returning_data() {
    let f = Fixture::new();
    let outside = f.external_file();
    let alias = f.project().join("entrada/alias.txt");
    // A filesystem without hardlink support does not pass this gate:
    // fixture creation failure is a real failed test, not a silent skip.
    fs::hard_link(&outside, &alias).expect("fixture filesystem must support hardlinks");
    assert_eq!(
        read(&f, "entrada/alias.txt", 100),
        Err(ReadFailure::UnsafeObject)
    );
}

#[cfg(unix)]
fn link_file(target: &Path, link: &Path) {
    std::os::unix::fs::symlink(target, link).unwrap();
}

#[cfg(unix)]
fn link_directory(target: &Path, link: &Path) {
    std::os::unix::fs::symlink(target, link).unwrap();
}

#[cfg(windows)]
fn link_file(target: &Path, link: &Path) {
    std::os::windows::fs::symlink_file(target, link).expect("requires Windows symlink privilege");
}

#[cfg(windows)]
fn link_directory(target: &Path, link: &Path) {
    std::os::windows::fs::symlink_dir(target, link).expect("requires Windows symlink privilege");
}

#[test]
#[cfg_attr(
    windows,
    ignore = "run separately with Windows Developer Mode or symlink privilege"
)]
fn rejects_final_and_intermediate_symlinks_even_when_target_stays_inside() {
    let f = Fixture::new();
    let outside = f.external_file();
    f.write("entrada/sub/inside.txt", "inside");
    let project = f.project();
    link_file(&outside, &project.join("entrada/alias.txt"));
    link_file(
        &project.join("entrada/sub/inside.txt"),
        &project.join("entrada/alias_inside.txt"),
    );
    link_directory(&f.0.join("fora"), &project.join("entrada/alias_dir"));
    link_directory(
        &project.join("entrada/sub"),
        &project.join("entrada/alias_dir_inside"),
    );

    let results = [
        read(&f, "entrada/alias.txt", 100),
        read(&f, "entrada/alias_inside.txt", 100),
        read(&f, "entrada/alias_dir/dados.txt", 100),
        read(&f, "entrada/alias_dir_inside/inside.txt", 100),
        identity::read_fixture(&f, "entrada/alias.txt", 100),
        identity::read_fixture(&f, "entrada/alias_inside.txt", 100),
        identity::read_fixture(&f, "entrada/alias_dir/dados.txt", 100),
        identity::read_fixture(&f, "entrada/alias_dir_inside/inside.txt", 100),
    ];
    let invalid_roots = ["entrada/alias_dir", "entrada/alias_dir_inside"]
        .map(|name| identity::pin_fixture_root(&f, name));
    // Clean links explicitly; external targets are synthetic and safely
    // contained in the test fixture regardless.
    fs::remove_file(project.join("entrada/alias.txt")).unwrap();
    fs::remove_file(project.join("entrada/alias_inside.txt")).unwrap();
    #[cfg(windows)]
    {
        fs::remove_dir(project.join("entrada/alias_dir")).unwrap();
        fs::remove_dir(project.join("entrada/alias_dir_inside")).unwrap();
    }
    #[cfg(unix)]
    {
        fs::remove_file(project.join("entrada/alias_dir")).unwrap();
        fs::remove_file(project.join("entrada/alias_dir_inside")).unwrap();
    }
    for result in results {
        assert!(matches!(
            result,
            Err(ReadFailure::UnsafeObject | ReadFailure::Unavailable)
        ));
    }
    for result in invalid_roots {
        assert!(matches!(
            result,
            Err(ReadFailure::UnsafeObject | ReadFailure::Unavailable)
        ));
    }
}

#[cfg(windows)]
#[test]
fn rejects_junction_to_an_outside_fixture() {
    use std::process::Command;

    let f = Fixture::new();
    f.external_file();
    let junction = f.project().join("entrada/junction");
    let outside = f.0.join("fora");
    // Test setup only. Fixed PowerShell command, paths passed as values
    // through environment variables, no interpolation into command text.
    let output = Command::new("powershell.exe")
        .args(["-NoLogo", "-NoProfile", "-NonInteractive", "-Command",
            "$ErrorActionPreference = 'Stop'; New-Item -ItemType Junction -Path $env:ABSOLUTA_POC_LINK -Target $env:ABSOLUTA_POC_TARGET | Out-Null"])
        .env("ABSOLUTA_POC_LINK", &junction)
        .env("ABSOLUTA_POC_TARGET", &outside)
        .output().expect("PowerShell is needed for this Windows fixture");
    assert!(
        output.status.success(),
        "junction fixture could not be created"
    );
    let result = read(&f, "entrada/junction/dados.txt", 100);
    let pinned = identity::read_fixture(&f, "entrada/junction/dados.txt", 100);
    let invalid_root = identity::pin_fixture_root(&f, "entrada/junction");
    fs::remove_dir(&junction).unwrap();
    for result in [result, pinned] {
        assert!(matches!(
            result,
            Err(ReadFailure::UnsafeObject | ReadFailure::Unavailable)
        ));
    }
    assert!(matches!(
        invalid_root,
        Err(ReadFailure::UnsafeObject | ReadFailure::Unavailable)
    ));
}

// These exercise the exported host interface in the same fixture build.
#[derive(Default)]
struct HostOutput(String);

impl absoluta_core::RuntimeHost for HostOutput {
    fn emit_output(&mut self, text: &str) -> Result<(), String> {
        self.0.push_str(text);
        Ok(())
    }
}

#[test]
fn host_interface_requires_explicit_bootstrap_and_uses_selected_anchor() {
    use absoluta_core::{CapabilitySet, RuntimeLimits};
    let f = Fixture::new();
    f.write(
        "programa.abs",
        "read dados from: \"entrada/data.txt\"\nshow dados\nsave dados to: \"saida/out.txt\"",
    );
    f.write("entrada/data.txt", "correct");
    fs::create_dir(f.project().join("saida")).unwrap();
    let anchor = Dir::open_ambient_dir(&f.0, ambient_authority()).unwrap();
    let selected = "projeto/programa.abs";
    assert!(ControlledProject::open_at(&anchor, selected).is_err());
    assert!(!f.0.join("run-journal").exists());
    ControlledProject::initialize_at(&anchor, selected).unwrap();
    assert!(ControlledProject::initialize_at(&anchor, selected).is_err());
    let project = ControlledProject::open_at(&anchor, selected).unwrap();
    let source = project.diagnostic_source().unwrap();
    assert_eq!(source.name(), "programa.abs");
    assert_eq!(
        source.text(),
        "read dados from: \"entrada/data.txt\"\nshow dados\nsave dados to: \"saida/out.txt\""
    );

    let mut grants = grant(FileOperation::Read, "entrada");
    grants
        .grant_directory(
            FileOperation::WriteNew,
            RelativePath::parse("saida").unwrap(),
        )
        .unwrap();
    let mut host = HostOutput::default();
    let report = project
        .run(
            ExecutionConfig {
                grants: &grants,
                ceiling: None,
                capabilities: CapabilitySet::console(),
                limits: RuntimeLimits::default(),
            },
            &mut host,
        )
        .unwrap();
    assert!(report.result.is_ok());
    assert_eq!(host.0, "correct\n");
    assert_eq!(
        fs::read(f.project().join("saida/out.txt"))
            .unwrap()
            .as_slice(),
        b"correct"
    );
}

#[test]
fn host_interface_uses_supplied_console_authority_not_compatibility_default() {
    use absoluta_core::{CapabilitySet, DiagnosticCode, RuntimeLimits};
    let f = Fixture::new();
    f.write(
        "programa.abs",
        "show 1\nsave \"payload\" to: \"saida/out.txt\"",
    );
    fs::create_dir(f.project().join("saida")).unwrap();
    let anchor = Dir::open_ambient_dir(&f.0, ambient_authority()).unwrap();
    ControlledProject::initialize_at(&anchor, "projeto/programa.abs").unwrap();
    let project = ControlledProject::open_at(&anchor, "projeto/programa.abs").unwrap();
    let grants = grant(FileOperation::WriteNew, "saida");
    let mut host = HostOutput::default();
    let report = project
        .run(
            ExecutionConfig {
                grants: &grants,
                ceiling: None,
                capabilities: CapabilitySet::none(),
                limits: RuntimeLimits::default(),
            },
            &mut host,
        )
        .unwrap();
    assert_eq!(
        report.result.unwrap_err().code,
        DiagnosticCode::CapabilityDenied
    );
    assert!(report.records.is_empty());
    assert!(host.0.is_empty());
    assert!(!f.project().join("saida/out.txt").exists());
}

#[test]
fn host_interface_enforces_caller_runtime_limits_and_refuses_bad_selection() {
    use absoluta_core::{CapabilitySet, DiagnosticCode, RuntimeLimits};
    let f = Fixture::new();
    f.write("programa.abs", "show 1");
    let anchor = Dir::open_ambient_dir(&f.0, ambient_authority()).unwrap();
    assert!(matches!(
        ControlledProject::initialize_at(&anchor, "../programa.abs"),
        Err(AdapterError::InvalidPath)
    ));
    assert!(!f.0.join("run-journal").exists());
    ControlledProject::initialize_at(&anchor, "projeto/programa.abs").unwrap();
    let project = ControlledProject::open_at(&anchor, "projeto/programa.abs").unwrap();
    let mut host = HostOutput::default();
    let limits = RuntimeLimits {
        max_steps: 0,
        ..RuntimeLimits::default()
    };
    let report = project
        .run(
            ExecutionConfig {
                grants: &FileGrants::default(),
                ceiling: None,
                capabilities: CapabilitySet::console(),
                limits,
            },
            &mut host,
        )
        .unwrap();
    assert_eq!(
        report.result.unwrap_err().code,
        DiagnosticCode::RuntimeLimit
    );
    assert!(host.0.is_empty());
}
