use super::cli::{ApprovedReplacement, CliError, replace_copy_with};
use jueony_editor_native::{DocumentFormat, FileError};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    ffi::OsString,
    fs::{File, OpenOptions},
    io::{self, BufRead, Read, Write},
    os::windows::fs::{MetadataExt, OpenOptionsExt},
    path::{Component, Path, PathBuf, Prefix},
};
use windows::{Win32::UI::WindowsAndMessaging::{
    IDYES, MB_DEFBUTTON2, MB_ICONWARNING, MB_SETFOREGROUND, MB_YESNO, MessageBoxW,
}, core::{PCWSTR, w}};

const TOOL: &str = "jueony_save_edited_copy";
const VERSION: &str = "2025-11-25";
const MAX_LINE: usize = 16 * 1024;
const REPARSE: u32 = 0x400;
const OPEN_REPARSE: u32 = 0x0020_0000;
const BACKUP_SEMANTICS: u32 = 0x0200_0000;

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Proposal {
    source: String,
    target: String,
    source_sha256: String,
    section: usize,
    paragraph: usize,
    expected: String,
    replacement: String,
}

struct Root {
    path: PathBuf,
    // Hold each directory without write or delete sharing while resolving children by path.
    _directories: Vec<File>,
}

impl Root {
    fn open(path: &Path) -> io::Result<Self> {
        if !path.is_absolute() || !matches!(path.components().next(),
            Some(Component::Prefix(prefix)) if matches!(prefix.kind(), Prefix::Disk(_)))
        {
            return Err(io::Error::other("Use an absolute local drive path for the document root."));
        }
        let mut current = PathBuf::new();
        let mut directories = Vec::new();
        for component in path.components() {
            if matches!(component, Component::ParentDir | Component::CurDir) {
                return Err(io::Error::other("Invalid document root."));
            }
            current.push(component.as_os_str());
            if matches!(component, Component::Prefix(_)) { continue; }
            let handle = OpenOptions::new().access_mode(0x80).share_mode(1)
                .custom_flags(OPEN_REPARSE | BACKUP_SEMANTICS).open(&current)?;
            let metadata = handle.metadata()?;
            if !metadata.is_dir() || metadata.file_attributes() & REPARSE != 0 {
                return Err(io::Error::other("Document root traverses a reparse point or non-directory."));
            }
            directories.push(handle);
        }
        Ok(Self { path: current, _directories: directories })
    }

    fn file(&self, name: &str) -> Result<PathBuf, &'static str> {
        // This first server accepts ordinary file names directly under the pinned directory.
        let valid_name = name.chars().count() <= 96 && name.trim() == name
            && name.chars().all(|ch| ch.is_alphanumeric() || matches!(ch, ' ' | '_' | '-' | '.'));
        let (stem, extension) = name.rsplit_once('.').ok_or("Use an HWP or HWPX file name.")?;
        let reserved = stem.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
        if !valid_name || stem.is_empty() || stem.ends_with('.') || stem.ends_with(' ')
            || matches!(reserved.as_str(), "CON" | "PRN" | "AUX" | "NUL")
            || reserved.strip_prefix("COM").is_some_and(reserved_device_number)
            || reserved.strip_prefix("LPT").is_some_and(reserved_device_number)
            || ![ "hwp", "hwpx" ].iter().any(|format| extension.eq_ignore_ascii_case(format))
        {
            return Err("Use an ordinary HWP or HWPX file name in the configured root.");
        }
        Ok(self.path.join(name))
    }

    fn copy(&self, proposal: Proposal, confirm: impl FnOnce(&str) -> bool) -> Result<Value, String> {
        let source = self.file(&proposal.source)?;
        let target = self.file(&proposal.target)?;
        if ![&proposal.expected, &proposal.replacement].iter().all(|text| {
            text.chars().count() <= 160 && !text.chars().any(char::is_control)
        }) {
            return Err("Review supports up to 160 characters per text field without control characters.".into());
        }
        let file = OpenOptions::new().read(true).share_mode(1)
            .custom_flags(OPEN_REPARSE).open(&source).map_err(|_| "Cannot open the source.")?;
        let metadata = file.metadata().map_err(|_| "Cannot inspect the source.")?;
        if !metadata.is_file() || metadata.file_attributes() & REPARSE != 0 {
            return Err("Source must be an ordinary file.".into());
        }
        match target.symlink_metadata() {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            _ => return Err("Target must be a new path.".into()),
        }
        let args = [
            "--approve".into(), source.as_os_str().to_owned(), target.as_os_str().to_owned(),
            OsString::from(&proposal.source_sha256), proposal.section.to_string().into(),
            proposal.paragraph.to_string().into(), OsString::from(&proposal.expected),
            OsString::from(&proposal.replacement),
        ];
        let operation = ApprovedReplacement::parse(&args).map_err(|error| error.to_string())?;
        let mut output_sha256 = String::new();
        let result = replace_copy_with(operation, || {
            let message = format!(
                "Create a new edited copy?\n\nFolder: {:?}\nSource: {:?}\nTarget: {:?}\nSHA-256: {}\nSection: {}  Paragraph: {}\n\nOriginal: {:?}\nReplacement: {:?}",
                self.path, proposal.source, proposal.target, proposal.source_sha256,
                proposal.section, proposal.paragraph, proposal.expected, proposal.replacement,
            );
            confirm(&message)
        }, |editor, version, target| {
            let format = if target.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("hwp")) {
                DocumentFormat::Hwp
            } else {
                DocumentFormat::Hwpx
            };
            let bytes = editor.encode_document(version, format).map_err(CliError::Edit)?;
            let mut save = || -> io::Result<()> {
                let mut staged = tempfile::NamedTempFile::new_in(&self.path)?;
                staged.write_all(&bytes)?;
                staged.as_file().sync_all()?;
                staged.persist_noclobber(&target).map_err(|error| error.error)?;
                output_sha256 = format!("{:x}", Sha256::digest(&bytes));
                Ok(())
            };
            save().map_err(|error| CliError::SaveCopy(match error.kind() {
                io::ErrorKind::AlreadyExists => FileError::TargetExists,
                _ => FileError::WriteFailed,
            }))
        });
        drop(file);
        let mut result = result.map_err(|error| error.to_string())?;
        result["output"] = json!(proposal.target);
        result["outputSha256"] = json!(output_sha256);
        Ok(result)
    }
}

fn reserved_device_number(suffix: &str) -> bool {
    matches!(suffix, "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³")
}

fn confirm_on_desktop(message: &str) -> bool {
    let wide: Vec<_> = message.encode_utf16().chain([0]).collect();
    unsafe { MessageBoxW(None, PCWSTR(wide.as_ptr()), w!("Jueony — MCP edit approval"),
        MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING | MB_SETFOREGROUND) == IDYES }
}

pub(super) fn run(path: &Path) -> io::Result<()> {
    let root = Root::open(path)?;
    serve(io::stdin().lock(), io::stdout().lock(), &root, confirm_on_desktop)
}

fn serve(mut input: impl BufRead, mut output: impl Write, root: &Root, confirm: impl Fn(&str) -> bool) -> io::Result<()> {
    let mut initialized = false;
    let mut ready = false;
    let mut line = Vec::new();
    loop {
        line.clear();
        let count = (&mut input).take((MAX_LINE + 1) as u64).read_until(b'\n', &mut line)?;
        if count == 0 { return Ok(()); }
        if count > MAX_LINE { return Err(io::Error::other("MCP message exceeds the size limit.")); }
        let parsed = serde_json::from_slice::<Value>(&line);
        let reply = match parsed {
            Err(_) => rpc_error(Value::Null, -32700, "Invalid JSON."),
            Ok(request) => {
                let method = request["method"].as_str();
                let id = request.get("id").filter(|id| id.is_string() || id.as_i64().is_some());
                if request["jsonrpc"] != "2.0" || method.is_none()
                    || (request.get("id").is_some() && id.is_none())
                {
                    rpc_error(Value::Null, -32600, "Invalid request.")
                } else if let Some(id) = id {
                    let result = match method {
                        Some("initialize") if !initialized && request["params"]["protocolVersion"].is_string() => {
                            initialized = true;
                            Ok(json!({ "protocolVersion": VERSION, "capabilities": {"tools":{}},
                                "serverInfo":{"name":"jueony-doc","version":env!("CARGO_PKG_VERSION")} }))
                        }
                        Some("ping") => Ok(json!({})),
                        Some("tools/list") if ready => Ok(json!({"tools": [tool()]})),
                        Some("tools/call") if ready && request["params"]["name"] == TOOL => {
                            let result = serde_json::from_value::<Proposal>(request["params"]["arguments"].clone())
                                .map_err(|_| "Invalid edit proposal.".to_string())
                                .and_then(|proposal| root.copy(proposal, &confirm));
                            Ok(match result {
                                Ok(value) => json!({"content":[{"type":"text","text":value.to_string()}]}),
                                Err(error) => json!({"isError":true,"content":[{"type":"text","text":error}]}),
                            })
                        }
                        _ => Err("Method or tool unavailable."),
                    };
                    match result {
                        Ok(value) => json!({"jsonrpc":"2.0","id":id,"result":value}),
                        Err(message) => rpc_error(id.clone(), -32601, message),
                    }
                } else {
                    if initialized && method == Some("notifications/initialized") { ready = true; }
                    continue;
                }
            }
        };
        serde_json::to_writer(&mut output, &reply)?;
        output.write_all(b"\n")?;
        output.flush()?;
    }
}

fn rpc_error(id: Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
}

fn tool() -> Value {
    json!({
        "name": TOOL,
        "description": "Request local user approval to replace one exact body paragraph in a new document copy.",
        "inputSchema": {"type":"object","additionalProperties":false,
            "required":["source","target","sourceSha256","section","paragraph","expected","replacement"],
            "properties":{
                "source":{"type":"string"}, "target":{"type":"string"},
                "sourceSha256":{"type":"string","pattern":"^[0-9a-fA-F]{64}$"},
                "section":{"type":"integer","minimum":0}, "paragraph":{"type":"integer","minimum":0},
                "expected":{"type":"string","maxLength":160}, "replacement":{"type":"string","maxLength":160}
            }}
    })
}


#[cfg(test)]
mod tests {
    use super::*;
    use jueony_editor_native::{Paragraph, ReplaceText, TextRange, open};
    use sha2::{Digest, Sha256};
    use std::{cell::Cell, fs};

    #[test]
    fn approved_complex_copy_keeps_readonly_source_and_concurrent_target() {
        let folder = tempfile::tempdir().unwrap();
        let root = Root::open(folder.path()).unwrap();
        let fixture = include_bytes!("../../../tests/fixtures/nr17-multipage-nested.hwpx");
        let source = folder.path().join("complex.hwpx");
        fs::write(&source, fixture).unwrap();
        let permissions = fs::metadata(&source).unwrap().permissions();
        let mut readonly = permissions.clone();
        readonly.set_readonly(true);
        fs::set_permissions(&source, readonly).unwrap();
        let mut editor = open();
        let version = editor.open_file(source.clone()).unwrap();
        // Select an ordinary body paragraph, since the fixture also has protected control anchors.
        let (paragraph, expected, replacement) = (0..32).find_map(|index| {
            let mut probe = open();
            let document = probe.open_document(fixture).unwrap();
            let paragraph = Paragraph { section: 0, index };
            let expected = probe.paragraph(document, paragraph).ok()?.to_owned();
            if expected.is_empty() || expected.chars().any(char::is_control) {
                return None;
            }
            let replacement = format!("가{}", &expected[expected.chars().next()?.len_utf8()..]);
            if replacement == expected { return None; }
            probe.replace_text(ReplaceText {
                version: document, range: TextRange { paragraph, bytes: 0..expected.len() },
                replacement: &replacement,
            }).ok()?;
            Some((paragraph, expected, replacement))
        }).expect("complex fixture should include editable body text");
        let reviewed = |target: &str| Proposal {
            source: "complex.hwpx".into(), target: target.into(),
            source_sha256: format!("{:x}", Sha256::digest(fixture)),
            section: 0, paragraph: paragraph.index, expected: expected.clone(), replacement: replacement.clone(),
        };
        let taken = folder.path().join("claimed.hwpx");
        let result = root.copy(reviewed("claimed.hwpx"), |_| {
            assert!(fs::OpenOptions::new().write(true).open(&source).is_err());
            fs::write(&taken, b"concurrent").unwrap();
            true
        });
        assert!(result.unwrap_err().contains("TargetExists"));
        assert_eq!(fs::read(&taken).unwrap(), b"concurrent");
        let approved = root.copy(reviewed("copy.hwpx"), |_| true).unwrap();
        let copy_path = folder.path().join("copy.hwpx");
        let saved = fs::read(&copy_path).unwrap();
        assert_eq!(approved["outputSha256"], format!("{:x}", Sha256::digest(&saved)));
        assert!(!fs::metadata(&copy_path).unwrap().permissions().readonly());
        let copy = editor.open_file(copy_path).unwrap();
        assert_eq!(editor.paragraph(copy, paragraph).unwrap(), replacement);
        let original_pages = editor.page_layout(version, 0..2).unwrap().pages;
        let copy_pages = editor.page_layout(copy, 0..2).unwrap().pages;
        assert_eq!(original_pages.len(), 2);
        assert_eq!(copy_pages.len(), 2);
        for (before, after) in original_pages.iter().zip(&copy_pages) {
            assert_eq!(before.pictures, after.pictures);
            assert_eq!(before.tables, after.tables);
        }
        assert_eq!(fs::read(&source).unwrap(), fixture);
        assert!(fs::metadata(&source).unwrap().permissions().readonly());
        fs::set_permissions(source, permissions).unwrap();
    }

    #[test]
    fn stdio_requires_local_approval_and_preserves_files() {
        let folder = tempfile::tempdir().unwrap();
        let root = Root::open(folder.path()).unwrap();
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        let paragraph = Paragraph { section: 0, index: 0 };
        let version = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "원문 🧭",
        }).unwrap();
        let original = editor.encode_document(version, DocumentFormat::Hwp).unwrap();
        fs::write(folder.path().join("source.hwp"), &original).unwrap();
        fs::write(folder.path().join("existing.hwpx"), b"keep").unwrap();
        let hash = format!("{:x}", Sha256::digest(&original));
        let calls = [
            ("../source.hwp", "outside.hwpx", hash.as_str()),
            ("source.hwp", "source.hwp", hash.as_str()),
            ("source.hwp", "existing.hwpx", hash.as_str()),
            ("source.hwp", "stale.hwpx", &"0".repeat(64)),
            ("source.hwp", "cancel.hwpx", hash.as_str()),
            ("source.hwp", "edited.hwpx", hash.as_str()),
            ("source.hwp", "claimed.hwpx", hash.as_str()),
        ];
        let mut messages = vec![
            json!({"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":VERSION}}),
            json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
            json!({"jsonrpc":"2.0","id":1,"method":"tools/list"}),
        ];
        for (index, (source, target, sha)) in calls.into_iter().enumerate() {
            messages.push(json!({"jsonrpc":"2.0","id":index+2,"method":"tools/call","params":{
                "name":TOOL,"arguments":{"source":source,"target":target,"sourceSha256":sha,
                    "section":0,"paragraph":0,"expected":"원문 🧭","replacement":"수정 🧭"}
            }}));
        }
        let mut forged = messages.last().unwrap().clone();
        forged["id"] = json!(9);
        forged["params"]["arguments"]["target"] = json!("forged.hwpx");
        forged["params"]["arguments"]["approved"] = json!(true);
        messages.push(forged);
        let input = messages.iter().map(Value::to_string).collect::<Vec<_>>().join("\n");
        let approval_count = Cell::new(0);
        let mut output = Vec::new();
        serve(input.as_bytes(), &mut output, &root, |message| {
            assert!(message.contains("원문 🧭") && message.contains("수정 🧭"));
            approval_count.set(approval_count.get() + 1);
            if message.contains("claimed.hwpx") {
                fs::write(folder.path().join("claimed.hwpx"), b"concurrent").unwrap();
                return true;
            }
            message.contains("edited.hwpx")
        }).unwrap();
        let results: Vec<Value> = output.split(|byte| *byte == b'\n').filter(|line| !line.is_empty())
            .map(|line| serde_json::from_slice(line).unwrap()).collect();
        assert_eq!(approval_count.get(), 3);
        assert_eq!(results[1]["result"]["tools"][0]["name"], TOOL);
        assert!(results[2..7].iter().all(|reply| reply["result"]["isError"] == true));
        assert!(results[7]["result"].get("isError").is_none());
        assert_eq!(results[8]["result"]["isError"], true);
        assert_eq!(results[9]["result"]["isError"], true);
        assert_eq!(fs::read(folder.path().join("claimed.hwpx")).unwrap(), b"concurrent");
        let saved = fs::read(folder.path().join("edited.hwpx")).unwrap();
        let result: Value = serde_json::from_str(results[7]["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(result["outputSha256"], format!("{:x}", Sha256::digest(saved)));
        for name in ["outside.hwpx", "stale.hwpx", "cancel.hwpx", "forged.hwpx"] {
            assert!(!folder.path().join(name).exists());
        }
        assert_eq!(fs::read(folder.path().join("source.hwp")).unwrap(), original);
        assert_eq!(fs::read(folder.path().join("existing.hwpx")).unwrap(), b"keep");
        let mut reopened = open();
        let copy = reopened.open_file(folder.path().join("edited.hwpx")).unwrap();
        assert_eq!(reopened.paragraph(copy, paragraph).unwrap(), "수정 🧭");
    }
}
