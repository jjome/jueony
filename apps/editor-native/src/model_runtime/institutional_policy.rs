//! Opt-in policy for callers that control the source and classification of outbound data.
use super::{
    AnthropicMessages, ApiKey, Cancellation, GeminiGenerateContent, GenerationOutcome,
    GenerationRequest, HyperClovaChatCompletions, ModelFailure, ModelReferenceData, ModelSelection,
    NetworkConsent, OpenAiResponses, ProviderId, ProviderPort,
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{collections::{HashMap, HashSet}, ffi::OsString, fmt, fs::File, io::Read, path::{Path, PathBuf}, time::Duration};

const MAX_POLICY_BYTES: u64 = 64 * 1024;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum UploadClass {
    Prompt,
    SelectedBody,
    ReferenceExcerpt,
}

#[derive(Debug, Eq, PartialEq)]
pub enum PolicyError {
    Read,
    InvalidConfiguration,
    DestinationDenied,
    UploadDenied,
    ApprovalRequired,
}

impl fmt::Display for PolicyError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str(match self {
            Self::Read => "기관 전송 정책 파일을 읽을 수 없습니다.",
            Self::InvalidConfiguration => "기관 전송 정책 구성이 올바르지 않습니다.",
            Self::DestinationDenied => "기관 정책에서 이 모델과 전송 주소를 허용하지 않습니다.",
            Self::UploadDenied => "기관 정책에서 이 자료 유형의 전송을 허용하지 않습니다.",
            Self::ApprovalRequired => "이 모델과 전송 주소를 먼저 확인해야 합니다.",
        })
    }
}

pub const POLICY_PATH_VARIABLE: &str = "JUEONY_INSTITUTION_POLICY";
pub const POLICY_SHA256_VARIABLE: &str = "JUEONY_INSTITUTION_POLICY_SHA256";

/// A partial policy configuration is still managed. Account operations can make this check
/// without opening a policy file, since no policy rule authorizes a Google sign-in endpoint.
pub fn has_policy_setting() -> bool {
    std::env::var_os(POLICY_PATH_VARIABLE).is_some() || std::env::var_os(POLICY_SHA256_VARIABLE).is_some()
}

/// Captures the configured path and exact bytes for later approval revalidation.
/// An explicit override can supply a path or suppress environment lookup.
pub fn configured_policy_snapshot(
    path_override: Option<Option<OsString>>,
) -> Result<Option<(PathBuf, [u8; 32])>, PolicyError> {
    read_policy_snapshot(path_override.unwrap_or_else(|| std::env::var_os(POLICY_PATH_VARIABLE)))
}

fn read_policy_snapshot(path: Option<OsString>) -> Result<Option<(PathBuf, [u8; 32])>, PolicyError> {
    let path = path.map(PathBuf::from);
    let Some(bytes) = read_configured_policy(path.as_deref())? else { return Ok(None) };
    Ok(path.map(|path| (path, Sha256::digest(&bytes).into())))
}

fn read_configured_policy(path: Option<&Path>) -> Result<Option<Vec<u8>>, PolicyError> {
    let pin = std::env::var_os(POLICY_SHA256_VARIABLE);
    let Some(path) = path else {
        return if pin.is_some() { Err(PolicyError::InvalidConfiguration) } else { Ok(None) };
    };
    if !path.is_absolute() {
        return Err(PolicyError::InvalidConfiguration);
    }
    let Some(pin) = pin else { return read_policy_file(path).map(Some) };
    let expected = pin.to_str().filter(|value| {
        value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
    }).ok_or(PolicyError::InvalidConfiguration)?;
    #[cfg(windows)]
    let bytes = read_local_policy_file(path)?;
    #[cfg(not(windows))]
    let bytes = read_policy_file(path)?;
    if !format!("{:x}", Sha256::digest(&bytes)).eq_ignore_ascii_case(expected) {
        return Err(PolicyError::InvalidConfiguration);
    }
    Ok(Some(bytes))
}

#[cfg(windows)]
fn read_local_policy_file(path: &Path) -> Result<Vec<u8>, PolicyError> {
    let name = path.file_name().ok_or(PolicyError::InvalidConfiguration)?;
    let parent = path.parent().ok_or(PolicyError::InvalidConfiguration)?;
    let directory = crate::workspaces::CheckedDirectory::open_local_for_preview(parent)
        .map_err(|_| PolicyError::Read)?;
    let (file, _) = directory.open_regular_readonly(name).map_err(|_| PolicyError::Read)?;
    read_policy_bytes(file)
}

fn read_policy_file(path: &Path) -> Result<Vec<u8>, PolicyError> {
    read_policy_bytes(File::open(path).map_err(|_| PolicyError::Read)?)
}

fn read_policy_bytes(reader: impl Read) -> Result<Vec<u8>, PolicyError> {
    let mut bytes = Vec::new();
    reader.take(MAX_POLICY_BYTES + 1).read_to_end(&mut bytes).map_err(|_| PolicyError::Read)?;
    if bytes.len() as u64 > MAX_POLICY_BYTES {
        return Err(PolicyError::InvalidConfiguration);
    }
    Ok(bytes)
}

/// A missing setting leaves the ordinary app path available. A set value must
/// resolve to a readable absolute policy path or the managed request stops.
pub fn check_configured_request(
    path: Option<&Path>, request: &GenerationRequest<'_>,
    includes_selected_body: bool, includes_references: bool,
) -> Result<(), PolicyError> {
    let Some(bytes) = read_configured_policy(path)? else { return Ok(()) };
    let policy = InstitutionalPolicy::decode(&bytes)?;
    let classes = upload_classes(includes_selected_body, includes_references);
    policy.authorize(request.selection, &request.selection.destination(), &classes, request.prompt, request.consent)?;
    Ok(())
}

/// Judges `request` against the policy bytes reviewed at approval. The file is read once: the
/// fingerprint check and the verdict use the same buffer, so a file swapped between the two
/// steps cannot pass the check with one content and decide with another. A changed, unreadable
/// or removed file refuses the request.
pub fn check_reviewed_request(
    path: &Path, reviewed: &[u8; 32], request: &GenerationRequest<'_>,
    includes_selected_body: bool, includes_references: bool,
) -> Result<(), PolicyError> {
    let bytes = read_configured_policy(Some(path))?.ok_or(PolicyError::Read)?;
    let digest: [u8; 32] = Sha256::digest(&bytes).into();
    if digest != *reviewed {
        return Err(PolicyError::ApprovalRequired);
    }
    after_policy_read();
    let policy = InstitutionalPolicy::decode(&bytes)?;
    let classes = upload_classes(includes_selected_body, includes_references);
    policy.authorize(request.selection, &request.selection.destination(), &classes, request.prompt, request.consent)?;
    Ok(())
}

#[cfg(test)]
thread_local! {
    /// Runs once between the read and the verdict of [`check_reviewed_request`], so a test can
    /// change the file at that point.
    pub(crate) static AFTER_POLICY_READ: std::cell::RefCell<Option<Box<dyn FnOnce()>>> =
        const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
fn after_policy_read() {
    if let Some(hook) = AFTER_POLICY_READ.with(|hook| hook.borrow_mut().take()) {
        hook();
    }
}

#[cfg(not(test))]
fn after_policy_read() {}

fn upload_classes(includes_selected_body: bool, includes_references: bool) -> Vec<UploadClass> {
    let mut classes = vec![UploadClass::Prompt];
    if includes_selected_body {
        classes.push(UploadClass::SelectedBody);
    }
    if includes_references {
        classes.push(UploadClass::ReferenceExcerpt);
    }
    classes
}

#[derive(Debug, Eq, PartialEq)]
pub enum DispatchError {
    Policy(PolicyError),
    Model(ModelFailure),
}

pub struct InstitutionalRequest<'a> {
    pub generation: GenerationRequest<'a>,
    pub reviewed_destination: &'a str,
    pub includes_selected_body: bool,
    pub references: Option<ModelReferenceData>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Configuration {
    version: u32,
    rules: Vec<Rule>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rule {
    provider: Provider,
    model: String,
    destination: String,
    uploads: Vec<UploadClass>,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Provider {
    OpenAi,
    Anthropic,
    Gemini,
    HyperClova,
}

pub struct InstitutionalPolicy {
    rules: HashMap<String, HashMap<String, HashSet<UploadClass>>>,
}

impl InstitutionalPolicy {
    /// Managed dispatch uses only the built-in provider for the approved selection.
    pub fn generate(
        &self, request: InstitutionalRequest<'_>, key: &ApiKey,
        cancellation: &Cancellation, timeout: Duration,
    ) -> Result<GenerationOutcome, DispatchError> {
        let provider: &dyn ProviderPort = match request.generation.selection.provider() {
            ProviderId::OpenAiResponses => &OpenAiResponses::new(),
            ProviderId::AnthropicMessages => &AnthropicMessages::new(),
            ProviderId::GeminiGenerateContent => &GeminiGenerateContent::new(),
            ProviderId::HyperClovaChatCompletions => &HyperClovaChatCompletions::new(),
            ProviderId::OpenAiCompatibleLoopback(_) => {
                return Err(DispatchError::Policy(PolicyError::DestinationDenied));
            }
        };
        self.generate_with(provider, request, key, cancellation, timeout)
    }

    fn generate_with(
        &self, provider: &dyn ProviderPort, request: InstitutionalRequest<'_>, key: &ApiKey,
        cancellation: &Cancellation, timeout: Duration,
    ) -> Result<GenerationOutcome, DispatchError> {
        let classes = upload_classes(request.includes_selected_body, request.references.is_some());
        let generation = request.generation;
        let approved = self.authorize(generation.selection, request.reviewed_destination, &classes,
            generation.prompt, generation.consent).map_err(DispatchError::Policy)?;
        match request.references {
            Some(references) => provider.generate_with_references(approved, references, key, cancellation, timeout),
            None => provider.generate(approved, key, cancellation, timeout),
        }.map_err(DispatchError::Model)
    }

    /// Validate a local policy with the runtime decoder without dispatching a request.
    #[cfg(windows)]
    pub fn inspect_local(path: &Path) -> Result<serde_json::Value, PolicyError> {
        let bytes = read_local_policy_file(path)?;
        let policy = Self::decode(&bytes)?;
        Ok(serde_json::json!({
            "version": 1,
            "sha256": format!("{:x}", Sha256::digest(&bytes)),
            "deniesAll": policy.rules.is_empty(),
            "destinationCount": policy.rules.len(),
            "destinationModelCount": policy.rules.values().map(|models| models.len()).sum::<usize>(),
        }))
    }

    /// Returns the configured rules and the SHA-256 of the exact bytes decoded, checking any provisioned pin.
    pub fn configured_with_sha256() -> Result<Option<(Self, [u8; 32])>, PolicyError> {
        let path = std::env::var_os(POLICY_PATH_VARIABLE).map(PathBuf::from);
        let Some(bytes) = read_configured_policy(path.as_deref())? else { return Ok(None) };
        Ok(Some((Self::decode(&bytes)?, Sha256::digest(&bytes).into())))
    }

    /// Reads a locally provisioned policy snapshot. An empty rules list denies all.
    pub fn read(reader: impl Read) -> Result<Self, PolicyError> {
        Self::decode(&read_policy_bytes(reader)?)
    }

    fn decode(body: &[u8]) -> Result<Self, PolicyError> {
        let config: Configuration = serde_json::from_slice(body).map_err(|_| PolicyError::InvalidConfiguration)?;
        if config.version != 1 {
            return Err(PolicyError::InvalidConfiguration);
        }
        let mut rules: HashMap<String, HashMap<String, HashSet<UploadClass>>> = HashMap::new();
        for rule in config.rules {
            let selection = match rule.provider {
                Provider::OpenAi => ModelSelection::openai(rule.model),
                Provider::Anthropic => ModelSelection::anthropic(rule.model),
                Provider::Gemini => ModelSelection::gemini(rule.model),
                Provider::HyperClova => ModelSelection::hyperclova(rule.model),
            }.map_err(|_| PolicyError::InvalidConfiguration)?;
            if rule.destination != selection.destination() || rule.uploads.is_empty() {
                return Err(PolicyError::InvalidConfiguration);
            }
            let allowed = rules.entry(rule.destination).or_default().entry(selection.name().to_owned()).or_default();
            for upload in rule.uploads {
                if !allowed.insert(upload) {
                    return Err(PolicyError::InvalidConfiguration);
                }
            }
        }
        Ok(Self { rules })
    }

    /// Call before dispatch. The trusted caller supplies the exact destination shown at review
    /// and classifies every payload component. Mixed transfers must pass for every class.
    pub fn authorize<'a>(
        &self, selection: &'a ModelSelection, reviewed_destination: &str,
        uploads: &[UploadClass], prompt: &'a str, consent: Option<&'a NetworkConsent>,
    ) -> Result<GenerationRequest<'a>, PolicyError> {
        let destination = selection.destination();
        if destination != reviewed_destination {
            return Err(PolicyError::DestinationDenied);
        }
        let allowed = self.rules.get(&destination).and_then(|models| models.get(selection.name()))
            .ok_or(PolicyError::DestinationDenied)?;
        if uploads.is_empty() || !uploads.iter().all(|class| allowed.contains(class)) {
            return Err(PolicyError::UploadDenied);
        }
        if !consent.is_some_and(|grant| grant.0 == *selection) {
            return Err(PolicyError::ApprovalRequired);
        }
        Ok(GenerationRequest { selection, prompt, consent })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn configured_snapshot_without_policy_is_available() {
        assert_eq!(read_policy_snapshot(None), Ok(None));
        assert_eq!(configured_policy_snapshot(Some(None)), Ok(None));
    }

    #[test]
    fn configured_snapshot_distinguishes_read_failure_and_size_limit() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("policy.json");
        let snapshot = || configured_policy_snapshot(Some(Some(path.clone().into_os_string())));
        assert_eq!(snapshot(), Err(PolicyError::Read));
        let mut bytes = vec![b' '; MAX_POLICY_BYTES as usize];
        std::fs::write(&path, &bytes).unwrap();
        assert!(matches!(snapshot(), Ok(Some((captured, _))) if captured == path));
        bytes.push(b' ');
        std::fs::write(&path, &bytes).unwrap();
        assert_eq!(snapshot(), Err(PolicyError::InvalidConfiguration));
    }

    #[test]
    fn configured_snapshot_detects_raw_byte_change_between_approval_checks() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("policy.json");
        let snapshot = || configured_policy_snapshot(Some(Some(path.clone().into_os_string())));
        let mut body = br#"{"version":1,"rules":[]} "#.to_vec();
        std::fs::write(&path, &body).unwrap();
        let first = snapshot().unwrap().unwrap();
        assert_eq!(first.0, path);
        assert_eq!(snapshot(), Ok(Some(first.clone())));
        assert!(InstitutionalPolicy::read(body.as_slice()).is_ok());

        *body.last_mut().unwrap() = b'\n';
        std::fs::write(&path, &body).unwrap();
        assert!(InstitutionalPolicy::read(body.as_slice()).is_ok());
        let changed = snapshot().unwrap().unwrap();
        assert_eq!(changed.0, path);
        assert_ne!(changed.1, first.1);
    }

    #[test]
    fn configured_rules_and_fingerprint_use_the_same_pinned_bytes() {
        use std::{fs::File, io::Write, process::Command};
        const CHILD_DIR: &str = "JUEONY_N028_SYNTHETIC_POLICY_CHILD_DIR";
        const CASE: &str = "model_runtime::institutional_policy::tests::configured_rules_and_fingerprint_use_the_same_pinned_bytes";
        let model = ModelSelection::hyperclova("HCX-005".into()).unwrap();
        let body = json!({"version": 1, "rules": [{"provider": "hyper_clova", "model": model.name(),
            "destination": model.destination(), "uploads": ["prompt"]}]}).to_string();
        let digest = Sha256::digest(body.as_bytes());
        if let Some(directory) = std::env::var_os(CHILD_DIR) {
            let path = PathBuf::from(directory).join("n028-synthetic-policy.json");
            assert_eq!(std::env::var_os(POLICY_PATH_VARIABLE).as_deref(), Some(path.as_os_str()));
            File::create_new(&path).unwrap().write_all(body.as_bytes()).unwrap();
            let (policy, actual) = InstitutionalPolicy::configured_with_sha256().unwrap().unwrap();
            assert_eq!(actual.as_slice(), &digest[..]);
            let grant = NetworkConsent::from_user_approval(&model);
            assert!(policy.authorize(&model, &model.destination(), &[UploadClass::Prompt], "synthetic", Some(&grant)).is_ok());
            assert!(matches!(policy.authorize(&model, &model.destination(), &[UploadClass::SelectedBody], "synthetic", Some(&grant)),
                Err(PolicyError::UploadDenied)));
            // Same valid rules, different exact bytes; the child's provisioned pin remains fixed.
            File::options().append(true).open(path).unwrap().write_all(b"\n").unwrap();
            assert!(matches!(InstitutionalPolicy::configured_with_sha256(), Err(PolicyError::InvalidConfiguration)));
            return;
        }
        let directory = tempfile::tempdir().unwrap();
        let child = Command::new(std::env::current_exe().unwrap()).args(["--exact", CASE, "--test-threads=1"])
            .env(CHILD_DIR, directory.path()).env(POLICY_PATH_VARIABLE, directory.path().join("n028-synthetic-policy.json"))
            .env(POLICY_SHA256_VARIABLE, format!("{digest:x}")).output().unwrap();
        let stdout = String::from_utf8_lossy(&child.stdout);
        let label = format!("test {CASE} ... ok");
        assert!(child.status.success() && stdout.lines().any(|line| line == label)
            && stdout.lines().any(|line| line.starts_with("test result: ok. 1 passed; 0 failed; 0 ignored;")),
            "{stdout}\n{}", String::from_utf8_lossy(&child.stderr));
    }

    #[test]
    fn rejects_bad_configuration_and_exact_destination_mismatches() {
        let rule = |destination| json!({
            "version":1, "rules":[{"provider":"open_ai","model":"synthetic",
                "destination":destination,"uploads":["prompt"]}]
        }).to_string();
        for url in ["http://api.openai.com/v1/responses", "https://example.invalid/v1/responses",
            "https://api.openai.com/v1/responses?extra", "https://api.openai.com:443/v1/responses"] {
            assert!(matches!(InstitutionalPolicy::read(rule(url).as_bytes()), Err(PolicyError::InvalidConfiguration)));
        }
        assert!(matches!(InstitutionalPolicy::read(&b"{bad"[..]), Err(PolicyError::InvalidConfiguration)));
        assert!(matches!(InstitutionalPolicy::read(vec![b' '; MAX_POLICY_BYTES as usize + 1].as_slice()),
            Err(PolicyError::InvalidConfiguration)));
        let model = ModelSelection::openai("synthetic".into()).unwrap();
        let destination = model.destination();
        let policy = InstitutionalPolicy::read(rule(&destination).as_bytes()).unwrap();
        let grant = NetworkConsent::from_user_approval(&model);
        let other = ModelSelection::openai("other".into()).unwrap();
        assert!(matches!(policy.authorize(&other, &destination, &[UploadClass::Prompt], "text", Some(&grant)),
            Err(PolicyError::DestinationDenied)));
        assert!(matches!(policy.authorize(&model, "https://example.invalid", &[UploadClass::Prompt], "text", Some(&grant)),
            Err(PolicyError::DestinationDenied)));
    }

    #[test]
    fn blocks_unapproved_and_mixed_payloads_before_dispatch() {
        use std::cell::Cell;
        struct Synthetic(Cell<usize>);
        impl ProviderPort for Synthetic {
            fn generate(
                &self, req: GenerationRequest<'_>, _: &ApiKey, _: &Cancellation, _: Duration,
            ) -> Result<GenerationOutcome, ModelFailure> {
                self.0.set(self.0.get() + 1);
                Ok(GenerationOutcome { selection: req.selection.clone(), text: req.prompt.into() })
            }
        }
        let model = ModelSelection::openai("synthetic".into()).unwrap();
        let destination = model.destination();
        let policy = InstitutionalPolicy::read(json!({"version":1,"rules":[{"provider":"open_ai","model":"synthetic",
            "destination":destination,"uploads":["prompt"]}]}).to_string().as_bytes()).unwrap();
        let grant = NetworkConsent::from_user_approval(&model);
        let provider = Synthetic(Cell::new(0));
        let send = |consent, includes_selected_body| policy.generate_with(&provider, InstitutionalRequest {
            generation: GenerationRequest { selection: &model, prompt: "synthetic", consent },
            reviewed_destination: &destination, includes_selected_body, references: None,
        }, &ApiKey::new("synthetic".into()).unwrap(), &Cancellation::default(), Duration::from_secs(1));
        assert!(matches!(send(None, false), Err(DispatchError::Policy(PolicyError::ApprovalRequired))));
        assert!(matches!(send(Some(&grant), true), Err(DispatchError::Policy(PolicyError::UploadDenied))));
        assert_eq!(provider.0.get(), 0);
        assert_eq!(send(Some(&grant), false).unwrap().text, "synthetic");
        assert_eq!(provider.0.get(), 1);
    }
}
