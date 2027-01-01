fn main() -> std::process::ExitCode {
    std::process::ExitCode::from(absoluta_postgres_poc::connection::worker_exit_code())
}
