use std::process::{Command, Output};

const SECRET: &str = "TEST_SECRET_MUST_NOT_APPEAR";

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_absoluta"))
        .args(args)
        .env("GEMINI_API_KEY", SECRET)
        .output()
        .unwrap()
}

#[test]
fn catalog_lists_default_profiles_without_accessing_provider() {
    let out = run(&["ai", "models"]);
    assert!(out.status.success(), "{out:?}");
    assert!(out.stderr.is_empty());
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(stdout.contains("local: qwen3:4b-instruct [ollama] (recommended default)"));
    assert!(stdout.contains("gemini: gemini-3.1-flash-lite [gemini]"));
    assert!(stdout.contains("Inference is not enabled"));
    assert!(!stdout.contains(SECRET));
}

#[test]
fn preview_accepts_custom_model_but_does_not_resolve_credentials() {
    for (profile, model, origin) in [
        ("local", "llama3.2:3b", "http://127.0.0.1:11434"),
        (
            "gemini",
            "gemini-3.5-flash-lite",
            "https://generativelanguage.googleapis.com",
        ),
    ] {
        let out = run(&["ai", "profile", profile, "--model", model]);
        assert!(out.status.success(), "{out:?}");
        assert!(out.stderr.is_empty());
        let stdout = String::from_utf8(out.stdout).unwrap();
        assert!(stdout.contains(&format!("Model: {model}")));
        assert!(stdout.contains(&format!("Origin: {origin}")));
        assert!(stdout.contains("AI profile preview (not saved)"));
        assert!(stdout.contains("No network requests made"));
        assert!(!stdout.contains(SECRET));
    }
}

#[test]
fn invalid_profile_requests_remain_usage_errors_without_echo() {
    for args in [
        &["ai"][..],
        &["ai", "models", "extra"],
        &["ai", "profile"],
        &["ai", "profile", "INVALID_SENTINEL"],
        &["ai", "profile", "local", "--model"],
        &["ai", "profile", "local", "--model", "model:cloud"],
        &[
            "ai",
            "profile",
            "gemini",
            "--model",
            "https://INVALID_SENTINEL",
        ],
        &["ai", "profile", "gemini", "--key", SECRET],
        &["run", "missing.abs", "--ai", "gemini"],
    ] {
        let out = run(args);
        assert_eq!(out.status.code(), Some(1), "{out:?}");
        assert!(out.stdout.is_empty());
        let stderr = String::from_utf8(out.stderr).unwrap();
        assert!(stderr.contains("ABS-CLI-001"), "{stderr}");
        assert!(!stderr.contains("INVALID_SENTINEL"));
        assert!(!stderr.contains(SECRET));
    }
}
