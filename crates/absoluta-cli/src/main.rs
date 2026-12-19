use std::process::ExitCode;

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);

    let argument = args.next();

    if args.next().is_some() {
        eprintln!("error[ABS-CLI-001]: unexpected argument");
        return ExitCode::from(1);
    }

    match argument {
        None => {
            print_help();
            ExitCode::SUCCESS
        }

        Some(arg) if arg == "--help" => {
            print_help();
            ExitCode::SUCCESS
        }

        Some(arg) if arg == "--version" => {
            println!("Absoluta CLI {}", env!("CARGO_PKG_VERSION"));
            println!("Absoluta Core {}", absoluta_core::VERSION);
            ExitCode::SUCCESS
        }

        Some(_) => {
            eprintln!("error[ABS-CLI-001]: unknown argument");
            ExitCode::from(1)
        }
    }
}

fn print_help() {
    println!("Absoluta CLI");
    println!();
    println!("Options:");
    println!("  --help      Show help");
    println!("  --version   Show version");
}
