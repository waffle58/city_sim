use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

fn main() -> ExitCode {
    if !run_cargo("build", &["--workspace"]) {
        return ExitCode::FAILURE;
    }

    if !run_cargo("test", &["--workspace"]) {
        return ExitCode::FAILURE;
    }

    let root = workspace_root();
    if !restart_godot(&root) {
        return ExitCode::FAILURE;
    }

    ExitCode::SUCCESS
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."))
}

fn run_cargo(subcommand: &str, args: &[&str]) -> bool {
    println!("\n==> cargo {subcommand} {}", args.join(" "));

    match Command::new("cargo").arg(subcommand).args(args).status() {
        Ok(status) if status.success() => true,
        Ok(status) => {
            eprintln!(
                "\nCommand failed: cargo {subcommand} {} (status: {status})",
                args.join(" ")
            );
            false
        }
        Err(error) => {
            eprintln!("\nCould not start Cargo for '{subcommand}': {error}");
            false
        }
    }
}

fn find_godot_executable(root: &Path) -> Option<PathBuf> {
    for var in ["GODOT_BIN", "GODOT4", "GODOT"] {
        if let Ok(value) = env::var(var) {
            let path = PathBuf::from(value.trim());
            if path.is_file() {
                return Some(path);
            }
        }
    }

    let vscode_settings = root.join(".vscode").join("settings.json");
    if let Ok(contents) = fs::read_to_string(&vscode_settings) {
        if let Some(value) = extract_json_string(&contents, "godotTools.editorPath.godot4") {
            let path = PathBuf::from(value);
            if path.is_file() {
                return Some(path);
            }
        }
    }

    for candidate in ["godot4", "godot"] {
        if Command::new(candidate)
            .arg("--version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
        {
            return Some(PathBuf::from(candidate));
        }
    }

    None
}

fn extract_json_string(contents: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let after_key = contents.split_once(&needle)?.1;
    let after_colon = after_key.split_once(':')?.1.trim_start();
    let rest = after_colon.strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                '\\' => out.push('\\'),
                '"' => out.push('"'),
                '/' => out.push('/'),
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                other => {
                    out.push('\\');
                    out.push(other);
                }
            },
            other => out.push(other),
        }
    }
    None
}

fn restart_godot(root: &Path) -> bool {
    let godot_project = root.join("godot");
    if !godot_project.join("project.godot").is_file() {
        eprintln!("\nGodot project not found at {}", godot_project.display());
        return false;
    }

    let Some(godot_exe) = find_godot_executable(root) else {
        eprintln!(
            "\nCould not locate Godot executable. Set GODOT_BIN or 'godotTools.editorPath.godot4' in .vscode/settings.json."
        );
        return false;
    };

    println!("\n==> closing any running Godot / CitySim instances");
    if !close_godot_instances() {
        return false;
    }

    println!(
        "\n==> launching Godot editor ({}) with {}",
        godot_exe.display(),
        godot_project.display()
    );
    let mut cmd = Command::new(&godot_exe);
    cmd.arg("--path")
        .arg(&godot_project)
        .arg("-e")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        cmd.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
    }

    match cmd.spawn() {
        Ok(child) => {
            println!("Godot started (pid {}). GDExtension reloadable=true will load target/debug/city_bridge.dll.", child.id());
            true
        }
        Err(error) => {
            eprintln!("\nCould not start Godot ({}): {error}", godot_exe.display());
            false
        }
    }
}

#[cfg(windows)]
fn close_godot_instances() -> bool {
    let script = r#"
$procs = @(Get-Process -ErrorAction SilentlyContinue | Where-Object {
    $_.ProcessName -match '^(Godot|CitySim)'
})
if ($procs.Count -eq 0) {
    Write-Output 'No running Godot/CitySim instances found.'
    exit 0
}
foreach ($p in $procs) {
    Write-Output ("Closing " + $p.ProcessName + " (pid " + $p.Id + ")")
    try { [void]$p.CloseMainWindow() } catch {}
}
$deadline = (Get-Date).AddSeconds(3)
while ((Get-Date) -lt $deadline) {
    $alive = @($procs | Where-Object { -not $_.HasExited })
    if ($alive.Count -eq 0) { break }
    Start-Sleep -Milliseconds 150
}
foreach ($p in $procs) {
    if (-not $p.HasExited) {
        Write-Output ("Force-stopping " + $p.ProcessName + " (pid " + $p.Id + ")")
        Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
    }
}
Start-Sleep -Milliseconds 250
"#;

    match Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .status()
    {
        Ok(status) if status.success() => true,
        Ok(status) => {
            eprintln!("\nFailed to close Godot/CitySim instances (status: {status})");
            false
        }
        Err(error) => {
            eprintln!("\nCould not run PowerShell to close Godot/CitySim instances: {error}");
            false
        }
    }
}

#[cfg(not(windows))]
fn close_godot_instances() -> bool {
    let _ = Command::new("pkill")
        .args(["-f", "godot.*city_sim|CitySim"])
        .status();
    true
}
