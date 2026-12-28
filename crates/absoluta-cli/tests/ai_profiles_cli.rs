use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

const SECRET: &str = "TEST_SECRET_MUST_NOT_APPEAR";
static NEXT_ID: AtomicU64 = AtomicU64::new(0);

struct TestDir(PathBuf);

impl TestDir {
    fn new() -> Self {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("absoluta-ai-profiles-{}-{id}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_absoluta"))
            .current_dir(&self.0)
            .env("APPDATA", &self.0)
            .env("XDG_CONFIG_HOME", &self.0)
            .env("HOME", &self.0)
            .env("GEMINI_API_KEY", SECRET)
            .args(args)
            .output()
            .unwrap()
    }

    fn config(&self) -> PathBuf {
        self.0.join("absoluta").join("ai-profile.toml")
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn success(out: Output) -> String {
    assert!(out.status.success(), "{out:?}");
    assert!(out.stderr.is_empty());
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(!stdout.contains(SECRET));
    stdout
}

fn usage_error(out: Output) {
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(out.stdout.is_empty());
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(stderr.contains("ABS-CLI-001"), "{stderr}");
    assert!(!stderr.contains("INVALID_SENTINEL"));
    assert!(!stderr.contains(SECRET));
}

#[test]
fn help_advertises_only_approved_ai_command_order() {
    let dir = TestDir::new();
    let stdout = success(dir.run(&["--help"]));
    for command in ["list ai", "set ai NAME [--model MODEL]", "show ai"] {
        assert!(stdout.contains(command), "{stdout}");
    }
    for obsolete in ["ai list", "ai set", "ai status", "ai profile", "ai models"] {
        assert!(!stdout.contains(obsolete), "{stdout}");
    }
    assert!(!dir.config().exists());
}

#[test]
fn catalog_and_default_show_do_not_create_configuration() {
    let dir = TestDir::new();
    let stdout = success(dir.run(&["list", "ai"]));
    assert!(
        stdout.contains("local: qwen3:4b-instruct [ollama] (default when no preference is saved)")
    );
    assert!(stdout.contains("gemini: gemini-3.1-flash-lite [gemini]"));
    assert!(stdout.contains("openai: gpt-5.4-mini [openai]"));
    assert!(stdout.contains("Inference is not enabled"));

    let stdout = success(dir.run(&["show", "ai"]));
    assert!(stdout.contains("AI preference: default (not saved)"));
    assert!(stdout.contains("Profile: local"));
    assert!(stdout.contains("Model: qwen3:4b-instruct"));
    assert!(!dir.config().exists());
}

#[test]
fn set_persists_selection_across_processes_and_can_reset_default() {
    let dir = TestDir::new();
    let stdout = success(dir.run(&["set", "ai", "gemini"]));
    assert!(stdout.contains("AI preference saved."));
    assert!(stdout.contains("Model: gemini-3.1-flash-lite"));
    assert!(stdout.contains("Credential variable: GEMINI_API_KEY (not read)"));
    assert!(stdout.contains("No provider requests made."));
    let stdout = success(dir.run(&["show", "ai"]));
    assert!(stdout.contains("AI preference: saved"));
    assert!(stdout.contains("Profile: gemini"));
    assert!(stdout.contains("Model: gemini-3.1-flash-lite"));

    for (profile, model, origin) in [
        ("local", "llama3.2:3b", "http://127.0.0.1:11434"),
        (
            "gemini",
            "gemini-3.5-flash-lite",
            "https://generativelanguage.googleapis.com",
        ),
    ] {
        let stdout = success(dir.run(&["set", "ai", profile, "--model", model]));
        assert!(stdout.contains(&format!("Model: {model}")));
        assert!(stdout.contains(&format!("Origin: {origin}")));
        let stdout = success(dir.run(&["show", "ai"]));
        assert!(stdout.contains(&format!("Profile: {profile}")));
        assert!(stdout.contains(&format!("Model: {model}")));
        assert_eq!(
            fs::read_to_string(dir.config()).unwrap(),
            format!("version = 1\nprofile = \"{profile}\"\nmodel = \"{model}\"\n")
        );
    }

    success(dir.run(&["set", "ai", "gemini"]));
    let stdout = success(dir.run(&["show", "ai"]));
    assert!(stdout.contains("Model: gemini-3.1-flash-lite"));
}

#[test]
fn invalid_requests_preserve_existing_preference_and_do_not_echo_values() {
    let dir = TestDir::new();
    success(dir.run(&["set", "ai", "local"]));
    let original = fs::read(dir.config()).unwrap();
    for args in [
        &["ai"][..],
        &["ai", "list"],
        &["ai", "set", "local"],
        &["ai", "status"],
        &["list"],
        &["set"],
        &["show"],
        &["list", "INVALID_SENTINEL"],
        &["show", "INVALID_SENTINEL"],
        &["set", "INVALID_SENTINEL", "gemini"],
        &["set", "ai", "local", "--model", "llama3.2", "extra"],
        &["list", "ai", "extra"],
        &["show", "ai", "extra"],
        &["ai", "models"],
        &["ai", "profile", "local"],
        &["set", "ai"],
        &["set", "ai", "INVALID_SENTINEL"],
        &["set", "ai", "local", "--model"],
        &["set", "ai", "local", "--model", "model:cloud"],
        &["set", "ai", "gemini", "--model", "https://INVALID_SENTINEL"],
        &["set", "ai", "gemini", "--key", SECRET],
        &["run", "missing.abs", "--ai", "INVALID_SENTINEL"],
    ] {
        usage_error(dir.run(args));
        assert_eq!(fs::read(dir.config()).unwrap(), original);
    }
}

#[test]
fn corrupted_preference_is_not_silently_accepted_but_explicit_set_repairs_it() {
    let dir = TestDir::new();
    success(dir.run(&["set", "ai", "local"]));
    fs::write(dir.config(), b"version = 999\n").unwrap();
    usage_error(dir.run(&["show", "ai"]));
    success(dir.run(&["list", "ai"]));
    assert_eq!(fs::read(dir.config()).unwrap(), b"version = 999\n");
    success(dir.run(&["set", "ai", "gemini"]));
    let stdout = success(dir.run(&["show", "ai"]));
    assert!(stdout.contains("Profile: gemini"));
}

#[test]
fn non_regular_preference_is_rejected_without_replacement() {
    let dir = TestDir::new();
    fs::create_dir_all(dir.config()).unwrap();
    usage_error(dir.run(&["show", "ai"]));
    usage_error(dir.run(&["set", "ai", "gemini"]));
    assert!(dir.config().is_dir());
}

#[cfg(unix)]
#[test]
fn symlink_preference_is_not_read_or_replaced() {
    let dir = TestDir::new();
    let target = dir.0.join("sentinel.toml");
    fs::write(&target, b"preserve me").unwrap();
    fs::create_dir_all(dir.config().parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&target, dir.config()).unwrap();

    usage_error(dir.run(&["show", "ai"]));
    usage_error(dir.run(&["set", "ai", "gemini"]));
    assert_eq!(fs::read(&target).unwrap(), b"preserve me");
    assert!(fs::symlink_metadata(dir.config()).unwrap().is_symlink());
}

#[cfg(all(feature = "experimental-files", any(windows, unix)))]
#[test]
fn live_authorization_denial_never_invokes_provider() {
    let dir = TestDir::new();
    fs::create_dir(dir.0.join("project")).unwrap();
    fs::write(dir.0.join("project/example.abs"), b"").unwrap();
    success(dir.run(&["set", "ai", "local"]));
    let mismatch = dir.run(&["project/example.abs", "--ai", "gemini"]);
    assert!(!mismatch.status.success());
    assert!(String::from_utf8_lossy(&mismatch.stderr).contains("ABS-CAP-001"));
    assert!(mismatch.stdout.is_empty());
    success(dir.run(&["set", "ai", "gemini"]));
    let missing = Command::new(env!("CARGO_BIN_EXE_absoluta"))
        .current_dir(&dir.0)
        .env("APPDATA", &dir.0)
        .env("XDG_CONFIG_HOME", &dir.0)
        .env("HOME", &dir.0)
        .env_remove("GEMINI_API_KEY")
        .args(["project/example.abs", "--ai", "gemini"])
        .output()
        .unwrap();
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("ABS-CAP-001"));
    assert!(missing.stdout.is_empty());
    usage_error(dir.run(&["check", "project/example.abs", "--ai", "gemini"]));
    usage_error(dir.run(&["project/example.abs", "--ai", "gemini", "--ai", "gemini"]));
}

#[test]
fn openai_catalog_selection_uses_credential_name_without_reading_it() {
    let dir = TestDir::new();
    let out = success(dir.run(&["set", "ai", "openai"]));
    assert!(out.contains("Model: gpt-5.4-mini"));
    assert!(out.contains("Credential variable: OPENAI_API_KEY (not read)"));
    assert!(success(dir.run(&["show", "ai"])).contains("Origin: https://api.openai.com"));
}

#[test]
fn custom_requires_all_options_and_keeps_only_the_credential_name() {
    let dir = TestDir::new();
    let stdout = success(dir.run(&[
        "set",
        "ai",
        "custom",
        "--model",
        "author/model",
        "--url",
        "https://api.example.invalid/v1",
        "--key-env",
        "OTHER_API_KEY",
    ]));
    assert!(stdout.contains("URL: https://api.example.invalid/v1"));
    assert!(stdout.contains("Credential variable: OTHER_API_KEY (not read)"));
    let original = fs::read(dir.config()).unwrap();
    assert!(String::from_utf8_lossy(&original).contains("key_env = \"OTHER_API_KEY\""));
    assert!(success(dir.run(&["show", "ai"])).contains("Profile: custom"));
    for args in [
        &["set", "ai", "custom", "--model", "author/model"][..],
        &[
            "set",
            "ai",
            "gemini",
            "--url",
            "https://api.example.invalid/v1",
        ],
        &[
            "set",
            "ai",
            "custom",
            "--model",
            "author/model",
            "--url",
            "https://user@api.example.invalid/v1",
            "--key-env",
            "OTHER_API_KEY",
        ],
        &[
            "set",
            "ai",
            "custom",
            "--model",
            "author/model",
            "--url",
            "https://api.example.invalid/v1",
            "--key-env",
            "actual-secret",
        ],
    ] {
        usage_error(dir.run(args));
        assert_eq!(fs::read(dir.config()).unwrap(), original);
    }
    success(dir.run(&["set", "ai", "local"]));
    assert!(!String::from_utf8_lossy(&fs::read(dir.config()).unwrap()).contains("OTHER_API_KEY"));
}
