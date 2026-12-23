use std::process::{Command, ExitCode};

fn main() -> ExitCode {
    if !run_cargo("build", &["--workspace"]) {
        return ExitCode::FAILURE;
    }

    if !run_cargo("test", &["--workspace"]) {
        return ExitCode::FAILURE;
    }

    ExitCode::SUCCESS
}

fn run_cargo(subcommand: &str, args: &[&str]) -> bool {
    println!("\n==> cargo {subcommand} {}", args.join(" "));

    match Command::new("cargo")
        .arg(subcommand)
        .args(args)
        .status()
    {
        Ok(status) if status.success() => true,
        Ok(status) => {
            eprintln!("\nCommand failed: cargo {subcommand} {} (status: {status})", args.join(" "));
            false
        }
        Err(error) => {
            eprintln!("\nCould not start Cargo for '{subcommand}': {error}");
            false
        }
    }
}
