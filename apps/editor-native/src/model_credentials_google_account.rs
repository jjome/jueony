//! Registration-bound DPAPI records for a connected Google desktop account.
//!
//! One record belongs to one desktop registration (client ID and quota project). It shares the
//! provider key folder and its current-user DPAPI protection, but never a provider key slot.
use super::*;

/// Google access tokens are valid for at most one hour.
pub const MAX_ACCESS_LIFETIME: u64 = 3600;
const MAX_ACCESS_BYTES: usize = 2560;
const MAX_REFRESH_BYTES: usize = 1024;
const RECORD_VERSION: &str = "v2";
const SLOT_DOMAIN: &[u8] = b"Jueony.Native.GoogleDesktopAccount.v2\0";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GoogleRegistrationSlot([u8; DIGEST_SIZE]);

impl GoogleRegistrationSlot {
    pub fn for_registration(client_id: &str, project: &str) -> Self {
        let mut hash = Sha256::new();
        hash.update(SLOT_DOMAIN);
        hash.update(client_id.as_bytes());
        hash.update([0]);
        hash.update(project.as_bytes());
        Self(hash.finalize().into())
    }

    fn filename(self) -> String {
        let hex: String = self.0.into_iter().map(|byte| format!("{byte:02x}")).collect();
        format!("google-desktop-account-{RECORD_VERSION}-{hex}.dpapi")
    }
}

/// Identifies stored ciphertext so a late result cannot replace a newer connection.
pub type SlotFingerprint = Option<[u8; DIGEST_SIZE]>;

pub struct GoogleAccountRecord {
    issued_at: u64,
    expires_at: u64,
    access: Zeroizing<String>,
    refresh: Option<Zeroizing<String>>,
}

impl fmt::Debug for GoogleAccountRecord {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.debug_struct("GoogleAccountRecord")
            .field("issued_at", &self.issued_at)
            .field("expires_at", &self.expires_at)
            .field("access", &"[redacted]")
            .field("refresh", &self.refresh.as_ref().map(|_| "[redacted]"))
            .finish()
    }
}

impl GoogleAccountRecord {
    /// `issued_at` is sampled before the token request so transport time cannot extend the lease.
    pub fn new(
        issued_at: u64, lifetime: u64, access: Zeroizing<String>, refresh: Option<Zeroizing<String>>,
    ) -> Result<Self, CredentialError> {
        let expires_at = issued_at.checked_add(lifetime).ok_or(CredentialError::InvalidEntry)?;
        let record = Self { issued_at, expires_at, access, refresh };
        if !record.is_well_formed() {
            return Err(CredentialError::InvalidEntry);
        }
        Ok(record)
    }

    fn is_well_formed(&self) -> bool {
        let token = |value: &str, limit: usize| {
            !value.is_empty() && value.len() <= limit && value.bytes().all(|byte| byte.is_ascii_graphic())
        };
        let lifetime = self.expires_at.checked_sub(self.issued_at);
        lifetime.is_some_and(|lifetime| (1..=MAX_ACCESS_LIFETIME).contains(&lifetime))
            && token(&self.access, MAX_ACCESS_BYTES)
            && self.refresh.as_ref().is_none_or(|refresh| token(refresh, MAX_REFRESH_BYTES))
    }

    /// The access token while `now` is inside its lease.
    pub fn access_at(&self, now: u64) -> Option<&str> {
        (self.issued_at..self.expires_at).contains(&now).then_some(self.access.as_str())
    }

    pub fn refresh_token(&self) -> Option<&str> {
        self.refresh.as_ref().map(|refresh| refresh.as_str())
    }

    pub fn issued_at(&self) -> u64 {
        self.issued_at
    }

    pub fn expires_at(&self) -> u64 {
        self.expires_at
    }

    /// The same lease without its grant, for a grant Google refused (`invalid_grant`). A record
    /// without a grant is never renewed: the user connects again in the browser.
    pub fn without_grant(&self) -> Self {
        Self { issued_at: self.issued_at, expires_at: self.expires_at, access: self.access.clone(), refresh: None }
    }

    /// The token a revocation request names: the long-lived grant when one is stored.
    pub fn revocable_token(&self) -> &str {
        self.refresh_token().unwrap_or(self.access.as_str())
    }

    fn encode(&self) -> Result<Zeroizing<Vec<u8>>, CredentialError> {
        let refresh = self.refresh_token().unwrap_or("");
        let payload = Zeroizing::new(format!(
            "{RECORD_VERSION}\n{}\n{}\n{}\n{refresh}", self.issued_at, self.expires_at, self.access.as_str(),
        ).into_bytes());
        if payload.len() > MAX_KEY_BYTES {
            return Err(CredentialError::InvalidEntry);
        }
        Ok(payload)
    }

    fn decode(raw: &[u8]) -> Result<Self, CredentialError> {
        let text = str::from_utf8(raw).map_err(|_| CredentialError::Damaged)?;
        let mut parts = text.split('\n');
        let (Some(RECORD_VERSION), Some(issued), Some(expires), Some(access), Some(refresh), None) =
            (parts.next(), parts.next(), parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(CredentialError::Damaged);
        };
        let number = |value: &str| {
            let canonical = !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit())
                && (value == "0" || !value.starts_with('0'));
            canonical.then(|| value.parse::<u64>().ok()).flatten().ok_or(CredentialError::Damaged)
        };
        let record = Self {
            issued_at: number(issued)?,
            expires_at: number(expires)?,
            access: Zeroizing::new(access.to_owned()),
            refresh: (!refresh.is_empty()).then(|| Zeroizing::new(refresh.to_owned())),
        };
        if !record.is_well_formed() {
            return Err(CredentialError::Damaged);
        }
        Ok(record)
    }
}

pub struct GoogleAccountStore {
    files: CredentialStore,
}

/// A checked registration slot remains reserved until this value is dropped, including while
/// the worker is waiting for an explicitly approved remote revocation.
pub struct GoogleAccountLease<'a> {
    store: &'a GoogleAccountStore,
    slot: GoogleRegistrationSlot,
    _lock: File,
}

impl GoogleAccountLease<'_> {
    pub fn read(&self) -> Result<Option<GoogleAccountRecord>, CredentialError> {
        self.store.read(self.slot)
    }

    pub fn delete(self) -> Result<bool, CredentialError> {
        self.store.files.remove(&self.slot.filename())
    }
}

impl GoogleAccountStore {
    /// Opens the same app-owned folder that holds the provider key slots.
    pub fn open(directory: &Path) -> Result<Self, CredentialError> {
        Ok(Self { files: CredentialStore::open(directory)? })
    }

    pub fn read(&self, slot: GoogleRegistrationSlot) -> Result<Option<GoogleAccountRecord>, CredentialError> {
        let name = slot.filename();
        self.files.load(&name, |file| GoogleAccountRecord::decode(&read_payload(file, name.as_bytes())?))
    }

    /// Hashes the stored ciphertext without decrypting it. `None` means the slot is empty.
    pub fn fingerprint(&self, slot: GoogleRegistrationSlot) -> Result<SlotFingerprint, CredentialError> {
        self.files.load(&slot.filename(), |file| {
            let mut bytes = Vec::new();
            file.take((MAX_FILE_BYTES + 1) as u64).read_to_end(&mut bytes).map_err(file_error)?;
            if bytes.len() > MAX_FILE_BYTES {
                return Err(CredentialError::Damaged);
            }
            Ok(Sha256::digest(&bytes).into())
        })
    }

    fn lock_slot(&self, slot: GoogleRegistrationSlot) -> Result<GoogleAccountLease<'_>, CredentialError> {
        // The empty lock file has a stable name across slot deletion and replacement. Windows
        // owns the lock for the life of the handle, also when an editor process terminates.
        let path = self.files.directory.join(format!("{}.lock", slot.filename()));
        let lock = OpenOptions::new().read(true).write(true).create(true).truncate(false)
            .share_mode(FILE_SHARE_READ_WRITE).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .open(path).map_err(file_error)?;
        if !is_regular(&lock.metadata().map_err(file_error)?) {
            return Err(CredentialError::InvalidEntry);
        }
        match lock.try_lock() {
            Ok(()) => Ok(GoogleAccountLease { store: self, slot, _lock: lock }),
            Err(fs::TryLockError::WouldBlock) => Err(CredentialError::File(io::ErrorKind::WouldBlock, None)),
            Err(fs::TryLockError::Error(error)) => Err(file_error(error)),
        }
    }

    /// Checks the ciphertext fingerprint under the same cross-process lock as writers and removers.
    pub fn lock_if_unchanged(
        &self, slot: GoogleRegistrationSlot, seen: SlotFingerprint,
    ) -> Result<Option<GoogleAccountLease<'_>>, CredentialError> {
        let lease = self.lock_slot(slot)?;
        Ok((self.fingerprint(slot)? == seen).then_some(lease))
    }

    /// Publishes `record` only while the slot still holds what the caller saw when it started.
    /// A record this Windows account cannot read is kept for explicit removal.
    pub fn write_if_unchanged(
        &self, slot: GoogleRegistrationSlot, seen: SlotFingerprint, record: &GoogleAccountRecord,
    ) -> Result<bool, CredentialError> {
        let Some(lease) = self.lock_if_unchanged(slot, seen)? else { return Ok(false) };
        drop(lease.read()?);
        let name = slot.filename();
        let payload = record.encode()?;
        self.files.publish(&name, name.as_bytes(), &payload)?;
        Ok(true)
    }

    /// Removes the record only while the slot still holds what the caller saw.
    pub fn delete_if_unchanged(
        &self, slot: GoogleRegistrationSlot, seen: SlotFingerprint,
    ) -> Result<bool, CredentialError> {
        if seen.is_none() { return Ok(false) }
        let Some(lease) = self.lock_if_unchanged(slot, seen)? else { return Ok(false) };
        lease.delete()
    }

    /// Removes this registration's record whether or not it can still be decrypted.
    pub fn delete(&self, slot: GoogleRegistrationSlot) -> Result<bool, CredentialError> {
        self.lock_slot(slot)?.delete()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLIENT_A: &str = "100-synthetic-a.apps.googleusercontent.com";
    const CLIENT_B: &str = "200-synthetic-b.apps.googleusercontent.com";
    const PROJECT: &str = "synthetic-quota";
    const ISSUED: u64 = 1_800_000_000;
    const ACCESS: &str = "synthetic-account-access";
    const REFRESH: &str = "synthetic-account-refresh";

    fn slot(client: &str) -> GoogleRegistrationSlot {
        GoogleRegistrationSlot::for_registration(client, PROJECT)
    }

    fn record(access: &str, refresh: Option<&str>) -> GoogleAccountRecord {
        GoogleAccountRecord::new(ISSUED, MAX_ACCESS_LIFETIME, Zeroizing::new(access.to_owned()),
            refresh.map(|value| Zeroizing::new(value.to_owned()))).unwrap()
    }

    fn contains(haystack: &[u8], needle: &str) -> bool {
        haystack.windows(needle.len()).any(|window| window == needle.as_bytes())
    }

    #[test]
    fn google_account_record_round_trips_encrypted_and_restores_after_reopen() {
        let scratch = tempfile::tempdir().unwrap();
        let store = GoogleAccountStore::open(scratch.path()).unwrap();
        let slot = slot(CLIENT_A);
        assert!(store.read(slot).unwrap().is_none());
        assert_eq!(store.fingerprint(slot).unwrap(), None);
        assert_eq!(store.write_if_unchanged(slot, None, &record(ACCESS, Some(REFRESH))), Ok(true));

        let path = scratch.path().join(slot.filename());
        let ciphertext = fs::read(&path).unwrap();
        assert!(ciphertext.starts_with(FILE_HEADER));
        assert!(!contains(&ciphertext, ACCESS) && !contains(&ciphertext, REFRESH));
        assert!(!contains(&ciphertext, CLIENT_A) && !contains(&ciphertext, PROJECT));
        assert!(!slot.filename().contains("synthetic"));
        drop(store);

        let reopened = GoogleAccountStore::open(scratch.path()).unwrap();
        let restored = reopened.read(slot).unwrap().unwrap();
        assert_eq!(restored.access_at(ISSUED), Some(ACCESS));
        assert_eq!(restored.refresh_token(), Some(REFRESH));
        assert_eq!(restored.revocable_token(), REFRESH);
        assert_eq!((restored.issued_at(), restored.expires_at()), (ISSUED, ISSUED + MAX_ACCESS_LIFETIME));
        let shown = format!("{restored:?}");
        assert!(!shown.contains(ACCESS) && !shown.contains(REFRESH));
        assert_eq!(fs::read(path).unwrap(), ciphertext);
    }

    #[test]
    fn google_account_access_is_usable_only_inside_its_lease() {
        let access_only = record(ACCESS, None);
        assert_eq!(access_only.access_at(ISSUED - 1), None);
        assert_eq!(access_only.access_at(ISSUED), Some(ACCESS));
        assert_eq!(access_only.access_at(ISSUED + MAX_ACCESS_LIFETIME - 1), Some(ACCESS));
        assert_eq!(access_only.access_at(ISSUED + MAX_ACCESS_LIFETIME), None);
        assert_eq!(access_only.refresh_token(), None);
        assert_eq!(access_only.revocable_token(), ACCESS);
    }

    #[test]
    fn google_account_slots_are_registration_bound_and_preserve_provider_keys() {
        let scratch = tempfile::tempdir().unwrap();
        let store = GoogleAccountStore::open(scratch.path()).unwrap();
        let provider = ProviderId::GeminiGenerateContent;
        let key_path = scratch.path().join(Slot::for_provider(provider).unwrap().filename);
        store.files.set(provider, &ApiKey::new("synthetic-api-key".to_owned()).unwrap()).unwrap();
        let key_ciphertext = fs::read(&key_path).unwrap();

        let (a, b) = (slot(CLIENT_A), slot(CLIENT_B));
        assert_ne!(a, b);
        assert_ne!(a, GoogleRegistrationSlot::for_registration(CLIENT_A, "other-quota"));
        assert_eq!(store.write_if_unchanged(a, None, &record("synthetic-access-a", Some(REFRESH))), Ok(true));
        assert!(store.read(b).unwrap().is_none());
        assert_eq!(store.write_if_unchanged(b, None, &record("synthetic-access-b", None)), Ok(true));

        // Ciphertext copied into another registration's slot does not decrypt there.
        let a_path = scratch.path().join(a.filename());
        let b_path = scratch.path().join(b.filename());
        let b_ciphertext = fs::read(&b_path).unwrap();
        fs::write(&b_path, fs::read(&a_path).unwrap()).unwrap();
        assert!(matches!(store.read(b), Err(CredentialError::DecryptFailed(_))));
        fs::write(&b_path, &b_ciphertext).unwrap();
        assert_eq!(store.read(b).unwrap().unwrap().access_at(ISSUED), Some("synthetic-access-b"));

        assert_eq!(store.delete(a), Ok(true));
        assert_eq!(store.delete(a), Ok(false));
        assert!(store.read(a).unwrap().is_none());
        assert_eq!(fs::read(&b_path).unwrap(), b_ciphertext);
        assert_eq!(fs::read(&key_path).unwrap(), key_ciphertext);
        assert_eq!(store.files.get(provider).unwrap().unwrap().expose(), "synthetic-api-key");
    }

    #[test]
    fn google_account_late_result_cannot_replace_or_remove_a_newer_connection() {
        let scratch = tempfile::tempdir().unwrap();
        let store = GoogleAccountStore::open(scratch.path()).unwrap();
        let other_window = GoogleAccountStore::open(scratch.path()).unwrap();
        let slot = slot(CLIENT_A);
        let path = scratch.path().join(slot.filename());

        // A second window connects while the first attempt is still waiting.
        let seen_empty = store.fingerprint(slot).unwrap();
        assert_eq!(other_window.write_if_unchanged(slot, None, &record("synthetic-newer", Some(REFRESH))), Ok(true));
        let newer = fs::read(&path).unwrap();
        assert_eq!(store.write_if_unchanged(slot, seen_empty, &record("synthetic-late", None)), Ok(false));
        assert_eq!(fs::read(&path).unwrap(), newer);

        // A second window disconnects while a refresh result is still on its way.
        let seen_connected = store.fingerprint(slot).unwrap();
        assert!(seen_connected.is_some());
        assert_eq!(other_window.delete(slot), Ok(true));
        assert_eq!(store.write_if_unchanged(slot, seen_connected, &record("synthetic-late", None)), Ok(false));
        assert!(!path.exists());
        assert_eq!(store.delete_if_unchanged(slot, seen_connected), Ok(false));
        assert_eq!(store.delete_if_unchanged(slot, None), Ok(false));

        // The current fingerprint still allows replacement and removal.
        assert_eq!(store.write_if_unchanged(slot, None, &record("synthetic-current", None)), Ok(true));
        let current = store.fingerprint(slot).unwrap();
        assert_eq!(store.write_if_unchanged(slot, current, &record("synthetic-rotated", Some(REFRESH))), Ok(true));
        assert_eq!(store.delete_if_unchanged(slot, current), Ok(false));
        let rotated = store.fingerprint(slot).unwrap();
        assert_ne!(rotated, current);
        assert_eq!(store.read(slot).unwrap().unwrap().access_at(ISSUED), Some("synthetic-rotated"));
        // A worker holds this exact approval while a second store tries to change the slot.
        // Only the contested slot is busy. Closing the handle releases it for the next worker.
        let lease = store.lock_if_unchanged(slot, rotated).unwrap().unwrap();
        let busy = Err(CredentialError::File(io::ErrorKind::WouldBlock, None));
        std::thread::scope(|threads| {
            threads.spawn(|| {
                assert_eq!(other_window.write_if_unchanged(slot, rotated, &record("synthetic-racer", None)), busy);
                assert_eq!(other_window.delete_if_unchanged(slot, rotated), busy);
                assert_eq!(other_window.delete(slot), busy);
                let independent = GoogleRegistrationSlot::for_registration(CLIENT_B, PROJECT);
                assert_eq!(other_window.write_if_unchanged(independent, None, &record(ACCESS, None)), Ok(true));
            }).join().unwrap();
        });
        assert_eq!(lease.read().unwrap().unwrap().access_at(ISSUED), Some("synthetic-rotated"));
        drop(lease);
        assert_eq!(store.delete_if_unchanged(slot, rotated), Ok(true));
        assert!(!path.exists());
    }

    #[test]
    fn google_account_record_rejects_malformed_values_before_protection() {
        let new = |lifetime, access: &str, refresh: Option<&str>| {
            GoogleAccountRecord::new(ISSUED, lifetime, Zeroizing::new(access.to_owned()),
                refresh.map(|value| Zeroizing::new(value.to_owned()))).map(|_| ())
        };
        assert_eq!(new(MAX_ACCESS_LIFETIME, ACCESS, Some(REFRESH)), Ok(()));
        for (lifetime, access, refresh) in [
            (0, ACCESS, None),
            (MAX_ACCESS_LIFETIME + 1, ACCESS, None),
            (60, "", None),
            (60, "synthetic access", None),
            (60, "synthetic\naccess", None),
            (60, ACCESS, Some("")),
            (60, ACCESS, Some("synthetic\nrefresh")),
        ] {
            assert_eq!(new(lifetime, access, refresh), Err(CredentialError::InvalidEntry), "{lifetime} {access:?}");
        }
        assert_eq!(new(60, &"a".repeat(MAX_ACCESS_BYTES + 1), None), Err(CredentialError::InvalidEntry));
        assert_eq!(new(60, ACCESS, Some("r".repeat(MAX_REFRESH_BYTES + 1).as_str())), Err(CredentialError::InvalidEntry));
        assert!(GoogleAccountRecord::new(u64::MAX, 1, Zeroizing::new(ACCESS.to_owned()), None).is_err());
        let largest = GoogleAccountRecord::new(ISSUED, 60, Zeroizing::new("a".repeat(MAX_ACCESS_BYTES)),
            Some(Zeroizing::new("r".repeat(MAX_REFRESH_BYTES)))).unwrap();
        assert!(largest.encode().unwrap().len() <= MAX_KEY_BYTES);
    }

    #[test]
    fn google_account_decode_accepts_only_the_canonical_record_layout() {
        let valid = format!("v2\n{ISSUED}\n{}\n{ACCESS}\n{REFRESH}", ISSUED + 60);
        assert_eq!(GoogleAccountRecord::decode(valid.as_bytes()).unwrap().refresh_token(), Some(REFRESH));
        let access_only = format!("v2\n{ISSUED}\n{}\n{ACCESS}\n", ISSUED + 60);
        assert_eq!(GoogleAccountRecord::decode(access_only.as_bytes()).unwrap().refresh_token(), None);
        for damaged in [
            format!("v1\n{ISSUED}\n{}\n{ACCESS}\n", ISSUED + 60),
            format!("v2\n{ISSUED}\n{}\n{ACCESS}", ISSUED + 60),
            format!("v2\n{ISSUED}\n{}\n{ACCESS}\n{REFRESH}\nextra", ISSUED + 60),
            format!("v2\n0{ISSUED}\n{}\n{ACCESS}\n", ISSUED + 60),
            format!("v2\n+{ISSUED}\n{}\n{ACCESS}\n", ISSUED + 60),
            format!("v2\n{ISSUED}\n{ISSUED}\n{ACCESS}\n"),
            format!("v2\n{ISSUED}\n{}\n{ACCESS}\n", ISSUED + MAX_ACCESS_LIFETIME + 1),
            format!("v2\n{ISSUED}\n{}\n\n", ISSUED + 60),
            String::new(),
        ] {
            assert_eq!(GoogleAccountRecord::decode(damaged.as_bytes()).err(), Some(CredentialError::Damaged), "{damaged:?}");
        }
        assert_eq!(GoogleAccountRecord::decode(&[0xff, 0xfe]).err(), Some(CredentialError::Damaged));
    }

    #[test]
    fn google_account_damaged_slot_is_kept_until_the_user_removes_it() {
        let scratch = tempfile::tempdir().unwrap();
        let store = GoogleAccountStore::open(scratch.path()).unwrap();
        let slot = slot(CLIENT_A);
        let path = scratch.path().join(slot.filename());
        let damaged = b"synthetic-damaged-account-record";
        fs::write(&path, damaged).unwrap();

        assert_eq!(store.read(slot).err(), Some(CredentialError::Damaged));
        let seen = store.fingerprint(slot).unwrap();
        assert!(seen.is_some());
        assert_eq!(store.write_if_unchanged(slot, seen, &record(ACCESS, None)), Err(CredentialError::Damaged));
        assert_eq!(fs::read(&path).unwrap(), damaged);
        assert_eq!(store.delete(slot), Ok(true));
        assert_eq!(store.write_if_unchanged(slot, None, &record(ACCESS, None)), Ok(true));
        assert_eq!(store.read(slot).unwrap().unwrap().access_at(ISSUED), Some(ACCESS));
    }

    #[test]
    fn provider_key_slot_refuses_a_connected_account_access_token() {
        let scratch = tempfile::tempdir().unwrap();
        let store = CredentialStore::open(scratch.path()).unwrap();
        let bearer = ApiKey::google_account_bearer(Zeroizing::new(ACCESS.to_owned()), PROJECT).unwrap();
        assert!(bearer.is_account_access());
        assert!(!format!("{bearer:?}").contains(ACCESS));
        for provider in [ProviderId::GeminiGenerateContent, ProviderId::OpenAiResponses] {
            assert_eq!(store.set(provider, &bearer), Err(CredentialError::InvalidEntry));
            assert_eq!(store.set_if_absent(provider, &bearer), Err(CredentialError::InvalidEntry));
            assert!(store.get(provider).unwrap().is_none());
        }
        assert_eq!(fs::read_dir(scratch.path()).unwrap().count(), 0);
        for project in ["short", "Has-Upper-Case", "bad project", "bad\r\nheader: x"] {
            assert!(ApiKey::google_account_bearer(Zeroizing::new(ACCESS.to_owned()), project).is_err());
        }
    }
}
