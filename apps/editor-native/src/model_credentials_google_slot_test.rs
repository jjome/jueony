use super::*;
use std::sync::Arc;

// The storage contract is exercised with temporary registrations. No OAuth
// caller or credential selection is enabled in the release build.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Registration([u8; DIGEST_SIZE]);

impl Registration {
    fn synthetic(id: &str) -> Self {
        Self(Sha256::digest(id.as_bytes()).into())
    }

    fn filename(self) -> String {
        let hex: String = self.0.into_iter().map(|byte| format!("{byte:02x}")).collect();
        format!("google-desktop-oauth-v1-{hex}.dpapi")
    }
}

struct SyntheticToken(Zeroizing<Vec<u8>>);

impl SyntheticToken {
    fn from_bytes(raw: Zeroizing<Vec<u8>>) -> Result<Self, CredentialError> {
        if raw.is_empty() || raw.len() > MAX_KEY_BYTES || !raw.iter().all(u8::is_ascii_graphic) {
            return Err(CredentialError::Damaged);
        }
        Ok(Self(raw))
    }
}

struct Approval {
    owner: Arc<()>,
    registration: Registration,
    generation: u64,
}

struct GoogleSlots {
    files: CredentialStore,
    owner: Arc<()>,
    active: Option<Registration>,
    generation: u64,
}

impl GoogleSlots {
    fn open(directory: &Path) -> Result<Self, CredentialError> {
        Ok(Self {
            files: CredentialStore::open(directory)?, owner: Arc::new(()), active: None, generation: 0,
        })
    }

    fn approve(&mut self, registration: Registration) -> Approval {
        self.generation = self.generation.checked_add(1).unwrap();
        self.active = Some(registration);
        Approval { owner: self.owner.clone(), registration, generation: self.generation }
    }

    fn commit(&mut self, approval: &Approval, token: SyntheticToken) -> Result<bool, CredentialError> {
        if !self.is_current(approval) {
            return Ok(false);
        }
        self.active = None;
        let name = approval.registration.filename();
        drop(self.read(approval.registration)?);
        self.files.publish(&name, name.as_bytes(), token.0.as_slice())?;
        Ok(true)
    }

    fn is_current(&self, approval: &Approval) -> bool {
        Arc::ptr_eq(&self.owner, &approval.owner) && self.generation == approval.generation
            && self.active == Some(approval.registration)
    }

    fn read(&self, registration: Registration) -> Result<Option<SyntheticToken>, CredentialError> {
        let name = registration.filename();
        self.files.load(&name, |file| SyntheticToken::from_bytes(read_payload(file, name.as_bytes())?))
    }

    fn delete(&mut self, registration: Registration) -> Result<bool, CredentialError> {
        if self.active == Some(registration) {
            self.active = None;
        }
        self.files.remove(&registration.filename())
    }
}

fn token(bytes: &[u8]) -> SyntheticToken {
    SyntheticToken::from_bytes(Zeroizing::new(bytes.to_vec())).unwrap()
}

#[cfg(feature = "model-loopback-tests")]
#[path = "model_credentials_google_exchange_test.rs"]
mod google_exchange_tests;

#[test]
fn google_desktop_dpapi_slots_are_registration_bound_and_preserve_api_keys() {
    let scratch = tempfile::tempdir().unwrap();
    let a = Registration::synthetic("desktop-fixture-a");
    let b = Registration::synthetic("desktop-fixture-b");
    let provider = ProviderId::GeminiGenerateContent;
    let api_path = scratch.path().join(Slot::for_provider(provider).unwrap().filename);
    let a_path = scratch.path().join(a.filename());
    let b_path = scratch.path().join(b.filename());
    let mut store = GoogleSlots::open(scratch.path()).unwrap();
    store.files.set(provider, &ApiKey::new("synthetic-api-key".into()).unwrap()).unwrap();
    let api_ciphertext = fs::read(&api_path).unwrap();
    let approval = store.approve(a);
    assert_eq!(store.commit(&approval, token(b"synthetic-oauth-a")), Ok(true));
    assert!(store.read(b).unwrap().is_none());
    drop(store);

    let mut store = GoogleSlots::open(scratch.path()).unwrap();
    let restored = store.read(a).unwrap().unwrap();
    assert!(restored.0.as_slice() == b"synthetic-oauth-a");
    let replacement = store.approve(a);
    assert_eq!(store.commit(&approval, token(b"synthetic-prior-session")), Ok(false));
    assert_eq!(store.commit(&replacement, token(b"synthetic-oauth-updated")), Ok(true));
    assert!(store.read(a).unwrap().unwrap().0.as_slice() == b"synthetic-oauth-updated");
    let a_ciphertext = fs::read(&a_path).unwrap();
    assert!(!a_ciphertext.windows(b"synthetic-oauth-updated".len()).any(|window| window == b"synthetic-oauth-updated"));
    fs::write(&b_path, &a_ciphertext).unwrap();
    assert!(matches!(store.read(b), Err(CredentialError::DecryptFailed(_))));
    assert!(fs::read(&b_path).unwrap() == a_ciphertext);
    assert_eq!(store.delete(b), Ok(true));
    let approval = store.approve(b);
    assert_eq!(store.commit(&approval, token(b"synthetic-oauth-b")), Ok(true));
    let b_ciphertext = fs::read(&b_path).unwrap();
    assert_eq!(store.delete(a), Ok(true));
    assert_eq!(store.delete(a), Ok(false));
    assert!(store.read(a).unwrap().is_none());
    assert!(fs::read(b_path).unwrap() == b_ciphertext);
    assert!(fs::read(api_path).unwrap() == api_ciphertext);
    assert!(store.files.get(provider).unwrap().unwrap().expose() == "synthetic-api-key");
}

#[test]
fn google_desktop_dpapi_disallows_stale_replay_and_damaged_replacement() {
    let scratch = tempfile::tempdir().unwrap();
    let a = Registration::synthetic("desktop-fixture-a");
    let b = Registration::synthetic("desktop-fixture-b");
    let a_path = scratch.path().join(a.filename());
    let b_path = scratch.path().join(b.filename());
    let mut store = GoogleSlots::open(scratch.path()).unwrap();
    let approved = store.approve(a);
    assert_eq!(store.commit(&approved, token(b"synthetic-original")), Ok(true));
    let original = fs::read(&a_path).unwrap();
    assert_eq!(store.commit(&approved, token(b"synthetic-replay")), Ok(false));
    let stale = store.approve(a);
    let current = store.approve(b);
    assert_eq!(store.commit(&stale, token(b"synthetic-stale")), Ok(false));
    assert!(fs::read(&a_path).unwrap() == original);
    assert!(!b_path.exists());
    assert_eq!(store.delete(b), Ok(false));
    assert_eq!(store.commit(&current, token(b"synthetic-after-delete")), Ok(false));
    assert!(!b_path.exists());

    let damaged = b"synthetic-damaged-envelope";
    fs::write(&a_path, damaged).unwrap();
    assert!(matches!(store.read(a), Err(CredentialError::Damaged)));
    let approved = store.approve(a);
    assert_eq!(store.commit(&approved, token(b"synthetic-new")), Err(CredentialError::Damaged));
    assert!(fs::read(a_path).unwrap().as_slice() == damaged);
    assert!(!b_path.exists());
}
