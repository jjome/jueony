#[cfg(windows)]
mod cli {
    use std::error::Error;
    use std::ffi::OsStr;
    use std::io::{self, Write};
    use std::path::Path;

    use jueony_editor_native::{model_runtime::institutional_policy::InstitutionalPolicy, workspaces::WorkspaceStore};

    const USAGE: &str = "Usage:\n  jueony-workspace preview <absolute-export.json>\n  jueony-workspace import <absolute-export.json> <absolute-profile-directory> <preview-sha256>\n  jueony-workspace inspect <absolute-profile-directory>\n  jueony-workspace inspect-institution-policy <absolute-policy.json>\n  jueony-workspace preview-style-gallery <absolute-gallery.json> <absolute-workspaces-directory> <active-workspace-id>\n\nExport: UTF-8 JSON with format \"jueony-webview-workspace-export\", exportVersion 1, and state.version 1.\nPreview provides the SHA-256 of the exact input bytes. Import requires an existing profile directory without a workspace snapshot.";

    pub fn run() -> Result<(), Box<dyn Error>> {
        let args: Vec<_> = std::env::args_os().skip(1).collect();
        match args.as_slice() {
            [command, source] if command == "preview" => {
                print_json(&WorkspaceStore::preview_legacy_profile(Path::new(source))?)?;
            }
            [command, source, profile, workspace] if command == "preview-style-gallery" => {
                let id = workspace.to_str().ok_or("Expected an active workspace ID")?.parse::<u64>()?;
                print_json(&WorkspaceStore::preview_style_gallery_in(Path::new(profile), id, Path::new(source))?)?;
            }
            [command, source, profile, digest] if command == "import" => {
                let digest = digest.to_str().filter(|value| {
                    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
                }).ok_or("SHA-256 must be the lowercase hexadecimal preview digest")?;
                WorkspaceStore::open(Path::new(profile))?.import_previewed_legacy_profile(Path::new(source), digest)?;
            }
            [command, policy] if command == "inspect-institution-policy" => {
                let summary = InstitutionalPolicy::inspect_local(Path::new(policy))
                    .map_err(|error| error.to_string())?;
                print_json(&summary)?;
            }
            [command, profile] if command == "inspect" => {
                print_json(&WorkspaceStore::open(Path::new(profile))?.summary())?;
            }
            [command] if command == OsStr::new("--help") => println!("{USAGE}"),
            _ => return Err(USAGE.into()),
        }
        Ok(())
    }

    fn print_json(value: &impl serde::Serialize) -> Result<(), Box<dyn Error>> {
        let mut out = io::stdout().lock();
        serde_json::to_writer(&mut out, value)?;
        writeln!(out)?;
        Ok(())
    }
}

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    match cli::run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            std::process::ExitCode::FAILURE
        }
    }
}

#[cfg(not(windows))]
fn main() -> std::process::ExitCode {
    eprintln!("jueony-workspace requires Windows");
    std::process::ExitCode::FAILURE
}
