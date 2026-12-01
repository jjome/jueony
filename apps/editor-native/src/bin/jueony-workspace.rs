#[cfg(windows)]
mod cli {
    use std::error::Error;
    use std::ffi::OsStr;
    use std::io::{self, Write};
    use std::path::Path;

    use jueony_editor_native::{model_runtime::institutional_policy::InstitutionalPolicy, workspaces::WorkspaceStore};

    const USAGE: &str = "Usage:\n  jueony-workspace preview <absolute-export.json>\n  jueony-workspace import <absolute-export.json> <absolute-profile-directory> <preview-sha256>\n  jueony-workspace inspect <absolute-profile-directory>\n  jueony-workspace inspect-institution-policy <absolute-policy.json>\n  jueony-workspace preview-style-gallery <absolute-gallery.json> <absolute-workspaces-directory> <active-workspace-id>\n  jueony-workspace preview-model-keys <absolute-connections.dpapi> [<absolute-model-credentials-directory>]\n  jueony-workspace environment-defaults\n\nModel keys: preview-model-keys only reads the previous launcher's connection file for the current Windows account and lists connection names and outcomes. It prints no key and writes nothing.\n\nExport: UTF-8 JSON with format \"jueony-webview-workspace-export\", exportVersion 1, and state.version 1.\nPreview provides the SHA-256 of the exact input bytes. Import requires an existing profile directory without a workspace snapshot.";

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
            [command] if command == "environment-defaults" => {
                print_json(&environment_defaults())?;
            }
            [command, source] if command == "preview-model-keys" => {
                print_json(&model_key_preview(Path::new(source), None)?)?;
            }
            [command, source, credentials] if command == "preview-model-keys" => {
                print_json(&model_key_preview(Path::new(source), Some(Path::new(credentials)))?)?;
            }
            [command] if command == OsStr::new("--help") => println!("{USAGE}"),
            _ => return Err(USAGE.into()),
        }
        Ok(())
    }

    /// Lists every persisted environment setting with its native default and
    /// lifetime, and what is documented or still unmeasured for Hangul 2024.
    fn environment_defaults() -> serde_json::Value {
        use jueony_editor_native::environment_defaults::{HangulReference, SETTINGS};

        let settings: Vec<_> = SETTINGS.iter().map(|setting| {
            let (status, lifetime, source) = match setting.hangul {
                HangulReference::DocumentedLifetime { lifetime, source } => ("documented-lifetime", Some(lifetime.key()), Some(source)),
                HangulReference::NotMeasured => ("not-measured", None, None),
            };
            serde_json::json!({
                "key": setting.key,
                "label": setting.label,
                "file": setting.file,
                "lifetime": setting.lifetime.key(),
                "default": setting.default,
                "hangul": { "status": status, "lifetime": lifetime, "source": source },
                "transitions": setting.transitions,
            })
        }).collect();
        serde_json::json!({ "version": 1, "settings": settings })
    }

    /// Reads the previous launcher's connection file and prints names and
    /// outcomes only. Nothing is written and no key text leaves the process.
    fn model_key_preview(source: &Path, credentials: Option<&Path>) -> Result<serde_json::Value, Box<dyn Error>> {
        use jueony_editor_native::model_runtime::{
            ProviderId,
            legacy_connections::{LegacyKeyState, preview_legacy_keys},
            model_credentials::CredentialStore,
        };

        fn provider_name(provider: ProviderId) -> &'static str {
            match provider {
                ProviderId::OpenAiResponses => "openai-responses",
                ProviderId::AnthropicMessages => "anthropic-messages",
                ProviderId::GeminiGenerateContent => "gemini-generate-content",
                ProviderId::HyperClovaChatCompletions => "hyperclova-chat-completions",
                ProviderId::OpenAiCompatibleLoopback(_) => "openai-compatible-loopback",
            }
        }

        let store = credentials.map(CredentialStore::open).transpose()?;
        let preview = preview_legacy_keys(source, store.as_ref())?;
        let connections: Vec<_> = preview.entries().iter().map(|entry| {
            let (outcome, provider) = match entry.state {
                LegacyKeyState::Ready(provider) => ("ready", Some(provider)),
                LegacyKeyState::NativeKeyExists(provider) => ("native-key-exists", Some(provider)),
                LegacyKeyState::Ambiguous(provider) => ("ambiguous", Some(provider)),
                LegacyKeyState::CustomEndpoint => ("custom-endpoint", None),
                LegacyKeyState::NeedsGoogleSignIn => ("needs-google-sign-in", None),
                LegacyKeyState::NoNativeSlot => ("no-native-slot", None),
                LegacyKeyState::InvalidKey => ("invalid-key", None),
            };
            serde_json::json!({ "label": entry.label, "outcome": outcome, "provider": provider.map(provider_name) })
        }).collect();
        let importable: Vec<_> = preview.importable().into_iter().map(provider_name).collect();
        Ok(serde_json::json!({ "sha256": preview.sha256(), "importable": importable, "connections": connections }))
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
