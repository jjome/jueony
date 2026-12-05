//! DPAPI records for a ChatGPT account connected through "Sign in with ChatGPT".
//!
//! Two files share the provider key folder and its current-user DPAPI protection, never a
//! provider key slot. The agent file keeps this profile's installation ID and the client ID
//! OpenAI issued to it, so a later sign-in reuses the same registration. The account file keeps
//! the tokens of the current connection and is removed on disconnect; the agent file stays.
use super::*;

/// The longest access lease the editor accepts from OpenAI.
pub const MAX_ACCESS_LIFETIME: u64 = 30 * 24 * 3600;
const MAX_ACCESS_BYTES: usize = 6144;
const MAX_REFRESH_BYTES: usize = 1536;
const MAX_ID_BYTES: usize = 256;
const ACCOUNT_FILE: &str = "chatgpt-account-v1.dpapi";
const AGENT_FILE: &str = "chatgpt-agent-v1.dpapi";
const VERSION: &str = "v1";

/// Identifies stored ciphertext so a late result cannot replace a newer connection.
pub type AccountFingerprint = Option<[u8; DIGEST_SIZE]>;

fn identifier(value: &str) -> bool {
    !value.is_empty() && value.len() <= MAX_ID_BYTES
        && value.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"-_.:".contains(&byte))
}

fn token(value: &str, limit: usize) -> bool {
    !value.is_empty() && value.len() <= limit && value.bytes().all(|byte| byte.is_ascii_graphic())
}

fn number(value: &str) -> Result<u64, CredentialError> {
    let canonical = !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit())
        && (value == "0" || !value.starts_with('0'));
    canonical.then(|| value.parse::<u64>().ok()).flatten().ok_or(CredentialError::Damaged)
}

/// This profile's agent identity at OpenAI. Neither value is a secret, but both stay with the
/// account tokens under the same protection.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChatGptAgent {
    host_id: String,
    client_id: Option<String>,
}

impl ChatGptAgent {
    pub fn new(host_id: String, client_id: Option<String>) -> Result<Self, CredentialError> {
        let agent = Self { host_id, client_id };
        if !identifier(&agent.host_id) || agent.client_id.as_deref().is_some_and(|id| !identifier(id)) {
            return Err(CredentialError::InvalidEntry);
        }
        Ok(agent)
    }

    pub fn host_id(&self) -> &str {
        &self.host_id
    }

    /// The client ID OpenAI issued on the first sign-in, if there was one.
    pub fn client_id(&self) -> Option<&str> {
        self.client_id.as_deref()
    }

    fn encode(&self) -> Zeroizing<Vec<u8>> {
        Zeroizing::new(format!("{VERSION}\n{}\n{}", self.host_id, self.client_id.as_deref().unwrap_or("")).into_bytes())
    }

    fn decode(raw: &[u8]) -> Result<Self, CredentialError> {
        let text = str::from_utf8(raw).map_err(|_| CredentialError::Damaged)?;
        let mut parts = text.split('\n');
        let (Some(VERSION), Some(host), Some(client), None) = (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(CredentialError::Damaged);
        };
        Self::new(host.to_owned(), (!client.is_empty()).then(|| client.to_owned())).map_err(|_| CredentialError::Damaged)
    }
}

pub struct ChatGptAccountRecord {
    issued_at: u64,
    expires_at: u64,
    client_id: String,
    access: Zeroizing<String>,
    refresh: Zeroizing<String>,
}

impl fmt::Debug for ChatGptAccountRecord {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.debug_struct("ChatGptAccountRecord")
            .field("issued_at", &self.issued_at)
            .field("expires_at", &self.expires_at)
            .field("client_id", &self.client_id)
            .field("access", &"[redacted]")
            .field("refresh", &"[redacted]")
            .finish()
    }
}

impl ChatGptAccountRecord {
    /// `issued_at` is sampled before the token request so transport time cannot extend the lease.
    pub fn new(
        issued_at: u64, lifetime: u64, client_id: String, access: Zeroizing<String>, refresh: Zeroizing<String>,
    ) -> Result<Self, CredentialError> {
        let expires_at = issued_at.checked_add(lifetime).ok_or(CredentialError::InvalidEntry)?;
        let record = Self { issued_at, expires_at, client_id, access, refresh };
        if !record.is_well_formed() {
            return Err(CredentialError::InvalidEntry);
        }
        Ok(record)
    }

    fn is_well_formed(&self) -> bool {
        self.expires_at.checked_sub(self.issued_at).is_some_and(|lifetime| (1..=MAX_ACCESS_LIFETIME).contains(&lifetime))
            && identifier(&self.client_id)
            && token(&self.access, MAX_ACCESS_BYTES)
            && token(&self.refresh, MAX_REFRESH_BYTES)
    }

    /// The access token while `now` is inside its lease.
    pub fn access_at(&self, now: u64) -> Option<&str> {
        (self.issued_at..self.expires_at).contains(&now).then_some(self.access.as_str())
    }

    pub fn refresh_token(&self) -> &str {
        &self.refresh
    }

    /// The issued client these tokens belong to. Refresh and revocation name it.
    pub fn client_id(&self) -> &str {
        &self.client_id
    }

    pub fn issued_at(&self) -> u64 {
        self.issued_at
    }

    pub fn expires_at(&self) -> u64 {
        self.expires_at
    }

    fn encode(&self) -> Result<Zeroizing<Vec<u8>>, CredentialError> {
        let payload = Zeroizing::new(format!(
            "{VERSION}\n{}\n{}\n{}\n{}\n{}",
            self.issued_at, self.expires_at, self.client_id, self.access.as_str(), self.refresh.as_str(),
        ).into_bytes());
        if payload.len() > MAX_KEY_BYTES {
            return Err(CredentialError::InvalidEntry);
        }
        Ok(payload)
    }

    fn decode(raw: &[u8]) -> Result<Self, CredentialError> {
        let text = str::from_utf8(raw).map_err(|_| CredentialError::Damaged)?;
        let mut parts = text.split('\n');
        let (Some(VERSION), Some(issued), Some(expires), Some(client), Some(access), Some(refresh), None) = (
            parts.next(), parts.next(), parts.next(), parts.next(), parts.next(), parts.next(), parts.next(),
        ) else {
            return Err(CredentialError::Damaged);
        };
        let record = Self {
            issued_at: number(issued)?,
            expires_at: number(expires)?,
            client_id: client.to_owned(),
            access: Zeroizing::new(access.to_owned()),
            refresh: Zeroizing::new(refresh.to_owned()),
        };
        if !record.is_well_formed() {
            return Err(CredentialError::Damaged);
        }
        Ok(record)
    }
}

pub struct ChatGptAccountStore {
    files: CredentialStore,
}

/// The account file stays reserved until this value is dropped, including while the worker
/// waits for an explicitly approved remote revocation.
pub struct ChatGptAccountLease<'a> {
    store: &'a ChatGptAccountStore,
    _lock: File,
}

impl ChatGptAccountLease<'_> {
    pub fn read(&self) -> Result<Option<ChatGptAccountRecord>, CredentialError> {
        self.store.read()
    }

    pub fn delete(self) -> Result<bool, CredentialError> {
        self.store.files.remove(ACCOUNT_FILE)
    }
}

impl ChatGptAccountStore {
    /// Opens the same app-owned folder that holds the provider key slots.
    pub fn open(directory: &Path) -> Result<Self, CredentialError> {
        Ok(Self { files: CredentialStore::open(directory)? })
    }

    pub fn agent(&self) -> Result<Option<ChatGptAgent>, CredentialError> {
        self.files.load(AGENT_FILE, |file| ChatGptAgent::decode(&read_payload(file, AGENT_FILE.as_bytes())?))
    }

    /// Saves the agent identity. The installation ID never changes once saved: a different one
    /// is refused, so two windows cannot register this profile twice.
    pub fn save_agent(&self, agent: &ChatGptAgent) -> Result<(), CredentialError> {
        let _lock = self.lock(AGENT_FILE)?;
        if let Some(saved) = self.agent()? {
            if saved.host_id != agent.host_id {
                return Err(CredentialError::InvalidEntry);
            }
            if saved == *agent {
                return Ok(());
            }
        }
        self.files.publish(AGENT_FILE, AGENT_FILE.as_bytes(), &agent.encode())
    }

    pub fn read(&self) -> Result<Option<ChatGptAccountRecord>, CredentialError> {
        self.files.load(ACCOUNT_FILE, |file| ChatGptAccountRecord::decode(&read_payload(file, ACCOUNT_FILE.as_bytes())?))
    }

    /// Hashes the stored ciphertext without decrypting it. `None` means no account is stored.
    pub fn fingerprint(&self) -> Result<AccountFingerprint, CredentialError> {
        self.files.load(ACCOUNT_FILE, |file| {
            let mut bytes = Vec::new();
            file.take((MAX_FILE_BYTES + 1) as u64).read_to_end(&mut bytes).map_err(file_error)?;
            if bytes.len() > MAX_FILE_BYTES {
                return Err(CredentialError::Damaged);
            }
            Ok(Sha256::digest(&bytes).into())
        })
    }

    fn lock(&self, filename: &str) -> Result<File, CredentialError> {
        // The empty lock file keeps its name across deletion and replacement. Windows owns the
        // lock for the life of the handle, also when an editor process terminates.
        let path = self.files.directory.join(format!("{filename}.lock"));
        let lock = OpenOptions::new().read(true).write(true).create(true).truncate(false)
            .share_mode(FILE_SHARE_READ_WRITE).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .open(path).map_err(file_error)?;
        if !is_regular(&lock.metadata().map_err(file_error)?) {
            return Err(CredentialError::InvalidEntry);
        }
        match lock.try_lock() {
            Ok(()) => Ok(lock),
            Err(fs::TryLockError::WouldBlock) => Err(CredentialError::File(io::ErrorKind::WouldBlock, None)),
            Err(fs::TryLockError::Error(error)) => Err(file_error(error)),
        }
    }

    /// Checks the fingerprint under the same cross-process lock as writers and removers.
    pub fn lock_if_unchanged(&self, seen: AccountFingerprint) -> Result<Option<ChatGptAccountLease<'_>>, CredentialError> {
        let lease = ChatGptAccountLease { store: self, _lock: self.lock(ACCOUNT_FILE)? };
        Ok((self.fingerprint()? == seen).then_some(lease))
    }

    /// Publishes `record` only while the file still holds what the caller saw when it started.
    /// A record this Windows account cannot read is kept for explicit removal.
    pub fn write_if_unchanged(&self, seen: AccountFingerprint, record: &ChatGptAccountRecord) -> Result<bool, CredentialError> {
        let Some(lease) = self.lock_if_unchanged(seen)? else { return Ok(false) };
        drop(lease.read()?);
        self.files.publish(ACCOUNT_FILE, ACCOUNT_FILE.as_bytes(), &record.encode()?)?;
        Ok(true)
    }

    /// Removes the record only while the file still holds what the caller saw.
    pub fn delete_if_unchanged(&self, seen: AccountFingerprint) -> Result<bool, CredentialError> {
        if seen.is_none() {
            return Ok(false);
        }
        let Some(lease) = self.lock_if_unchanged(seen)? else { return Ok(false) };
        lease.delete()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ISSUED: u64 = 1_800_000_000;
    const CLIENT: &str = "oaiapp_synthetic";
    const ACCESS: &str = "synthetic-chatgpt-access";
    const REFRESH: &str = "synthetic-chatgpt-refresh";
    const HOST: &str = "urn:uuid:01234567-89ab-4cde-8f01-23456789abcd";

    fn record(access: &str) -> ChatGptAccountRecord {
        ChatGptAccountRecord::new(ISSUED, 3600, CLIENT.to_owned(), Zeroizing::new(access.to_owned()),
            Zeroizing::new(REFRESH.to_owned())).unwrap()
    }

    fn contains(haystack: &[u8], needle: &str) -> bool {
        haystack.windows(needle.len()).any(|window| window == needle.as_bytes())
    }

    #[test]
    fn chatgpt_account_round_trips_encrypted_beside_the_provider_keys() {
        let scratch = tempfile::tempdir().unwrap();
        let store = ChatGptAccountStore::open(scratch.path()).unwrap();
        let provider = ProviderId::OpenAiResponses;
        store.files.set(provider, &ApiKey::new("synthetic-api-key".to_owned()).unwrap()).unwrap();
        assert!(store.read().unwrap().is_none());
        assert_eq!(store.write_if_unchanged(None, &record(ACCESS)), Ok(true));

        let ciphertext = fs::read(scratch.path().join(ACCOUNT_FILE)).unwrap();
        assert!(ciphertext.starts_with(FILE_HEADER));
        assert!(!contains(&ciphertext, ACCESS) && !contains(&ciphertext, REFRESH) && !contains(&ciphertext, CLIENT));
        drop(store);

        let reopened = ChatGptAccountStore::open(scratch.path()).unwrap();
        let restored = reopened.read().unwrap().unwrap();
        assert_eq!(restored.access_at(ISSUED), Some(ACCESS));
        assert_eq!(restored.access_at(ISSUED + 3600), None);
        assert_eq!((restored.refresh_token(), restored.client_id()), (REFRESH, CLIENT));
        let shown = format!("{restored:?}");
        assert!(!shown.contains(ACCESS) && !shown.contains(REFRESH));
        assert_eq!(reopened.files.get(provider).unwrap().unwrap().expose(), "synthetic-api-key");
    }

    #[test]
    fn chatgpt_late_result_cannot_replace_or_remove_a_newer_connection() {
        let scratch = tempfile::tempdir().unwrap();
        let store = ChatGptAccountStore::open(scratch.path()).unwrap();
        let other = ChatGptAccountStore::open(scratch.path()).unwrap();
        let seen_empty = store.fingerprint().unwrap();
        assert_eq!(other.write_if_unchanged(None, &record("synthetic-newer")), Ok(true));
        assert_eq!(store.write_if_unchanged(seen_empty, &record("synthetic-late")), Ok(false));
        let current = store.fingerprint().unwrap();
        assert!(current.is_some());
        let lease = store.lock_if_unchanged(current).unwrap().unwrap();
        let busy = Err(CredentialError::File(io::ErrorKind::WouldBlock, None));
        std::thread::scope(|threads| {
            threads.spawn(|| {
                assert_eq!(other.write_if_unchanged(current, &record("synthetic-racer")), busy);
                assert_eq!(other.delete_if_unchanged(current), busy);
            }).join().unwrap();
        });
        assert_eq!(lease.read().unwrap().unwrap().access_at(ISSUED), Some("synthetic-newer"));
        drop(lease);
        assert_eq!(store.delete_if_unchanged(None), Ok(false));
        assert_eq!(store.delete_if_unchanged(current), Ok(true));
        assert!(store.read().unwrap().is_none());
    }

    #[test]
    fn chatgpt_agent_identity_survives_disconnect_and_keeps_its_installation_id() {
        let scratch = tempfile::tempdir().unwrap();
        let store = ChatGptAccountStore::open(scratch.path()).unwrap();
        assert!(store.agent().unwrap().is_none());
        let fresh = ChatGptAgent::new(HOST.to_owned(), None).unwrap();
        store.save_agent(&fresh).unwrap();
        let issued = ChatGptAgent::new(HOST.to_owned(), Some(CLIENT.to_owned())).unwrap();
        store.save_agent(&issued).unwrap();
        assert_eq!(store.write_if_unchanged(None, &record(ACCESS)), Ok(true));
        assert_eq!(store.delete_if_unchanged(store.fingerprint().unwrap()), Ok(true));
        assert_eq!(store.agent().unwrap(), Some(issued));
        let other = ChatGptAgent::new("urn:uuid:ffffffff-ffff-4fff-bfff-ffffffffffff".to_owned(), None).unwrap();
        assert_eq!(store.save_agent(&other), Err(CredentialError::InvalidEntry));
        assert!(ChatGptAgent::new("bad host".to_owned(), None).is_err());
        assert!(ChatGptAgent::new(HOST.to_owned(), Some("bad\nid".to_owned())).is_err());
    }

    #[test]
    fn chatgpt_record_rejects_malformed_values_and_layouts() {
        let new = |lifetime, client: &str, access: &str, refresh: &str| {
            ChatGptAccountRecord::new(ISSUED, lifetime, client.to_owned(), Zeroizing::new(access.to_owned()),
                Zeroizing::new(refresh.to_owned())).map(|_| ())
        };
        assert_eq!(new(MAX_ACCESS_LIFETIME, CLIENT, ACCESS, REFRESH), Ok(()));
        for (lifetime, client, access, refresh) in [
            (0, CLIENT, ACCESS, REFRESH),
            (MAX_ACCESS_LIFETIME + 1, CLIENT, ACCESS, REFRESH),
            (60, "", ACCESS, REFRESH),
            (60, "bad id", ACCESS, REFRESH),
            (60, CLIENT, "", REFRESH),
            (60, CLIENT, "has space", REFRESH),
            (60, CLIENT, ACCESS, ""),
            (60, CLIENT, ACCESS, "line\nbreak"),
        ] {
            assert_eq!(new(lifetime, client, access, refresh), Err(CredentialError::InvalidEntry), "{client} {access:?}");
        }
        let largest = ChatGptAccountRecord::new(ISSUED, 60, "c".repeat(MAX_ID_BYTES),
            Zeroizing::new("a".repeat(MAX_ACCESS_BYTES)), Zeroizing::new("r".repeat(MAX_REFRESH_BYTES))).unwrap();
        assert!(largest.encode().unwrap().len() <= MAX_KEY_BYTES);

        let valid = format!("v1\n{ISSUED}\n{}\n{CLIENT}\n{ACCESS}\n{REFRESH}", ISSUED + 60);
        assert_eq!(ChatGptAccountRecord::decode(valid.as_bytes()).unwrap().client_id(), CLIENT);
        for damaged in [
            format!("v2\n{ISSUED}\n{}\n{CLIENT}\n{ACCESS}\n{REFRESH}", ISSUED + 60),
            format!("v1\n{ISSUED}\n{}\n{CLIENT}\n{ACCESS}", ISSUED + 60),
            format!("v1\n{ISSUED}\n{}\n{CLIENT}\n{ACCESS}\n{REFRESH}\nextra", ISSUED + 60),
            format!("v1\n0{ISSUED}\n{}\n{CLIENT}\n{ACCESS}\n{REFRESH}", ISSUED + 60),
            format!("v1\n{ISSUED}\n{ISSUED}\n{CLIENT}\n{ACCESS}\n{REFRESH}"),
            String::new(),
        ] {
            assert_eq!(ChatGptAccountRecord::decode(damaged.as_bytes()).err(), Some(CredentialError::Damaged), "{damaged:?}");
        }
    }
}
