#![cfg(feature = "local-http")]

use std::path::PathBuf;
use std::process::Command;

use absoluta_server::http::serve_domain_fixture;
use tokio::sync::oneshot;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn generated_typescript_client_passes_against_real_loopback_fixture() {
    let (ready, addr) = oneshot::channel();
    let (stop, shutdown) = oneshot::channel();
    let server = tokio::spawn(serve_domain_fixture(ready, shutdown));
    let addr = addr.await.expect("domain fixture ready");

    let repository = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = tokio::task::spawn_blocking(move || {
        Command::new("node")
            .arg("contracts/f6d4-candidate/client.test.ts")
            .current_dir(repository)
            .env("ABSOLUTA_CANDIDATE_BASE_URL", format!("http://{addr}"))
            .output()
    })
    .await
    .expect("node test task")
    .expect("node is required to test the generated TypeScript client");

    let _ = stop.send(());
    server
        .await
        .expect("fixture supervisor")
        .expect("fixture shutdown");

    assert!(
        output.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        String::from_utf8_lossy(&output.stdout).contains("PASS: F6d.4 candidate TypeScript client")
    );
}
