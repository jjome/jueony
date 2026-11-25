use std::fmt;

use serde::{Deserialize, Serialize};

use super::{ModelFailure, ModelSelection, NetworkConsent, ProviderId};
use crate::workspaces::{ThreadId, WorkspaceId};

const FORMAT_VERSION: u8 = 1;
const MAX_SETTINGS_BYTES: usize = 4096;

/// The preference for one chat. Credentials and network destinations are not persisted here.
#[derive(Clone, Deserialize, Eq, PartialEq)]
#[serde(try_from = "StoredSettings")]
pub struct ChatModelSettings {
    workspace: WorkspaceId,
    thread: ThreadId,
    selection: ModelSelection,
}

impl fmt::Debug for ChatModelSettings {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.debug_struct("ChatModelSettings").finish_non_exhaustive()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChatModelSettingsError {
    InvalidData,
    UnsupportedVersion,
    WrongChat,
}

impl fmt::Display for ChatModelSettingsError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str(match self {
            Self::InvalidData => "채팅 모델 설정을 읽을 수 없습니다.",
            Self::UnsupportedVersion => "지원하지 않는 채팅 모델 설정 버전입니다.",
            Self::WrongChat => "다른 업무 또는 채팅의 모델 설정입니다.",
        })
    }
}

impl std::error::Error for ChatModelSettingsError {}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct StoredSettings {
    version: u8,
    workspace: WorkspaceId,
    thread: ThreadId,
    provider: StoredProvider,
    model: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum StoredProvider {
    OpenAi,
    Claude,
    Gemini,
    Hyperclova,
}

impl ChatModelSettings {
    pub fn new(workspace: WorkspaceId, thread: ThreadId, selection: ModelSelection) -> Self {
        Self { workspace, thread, selection }
    }

    pub fn selection(&self) -> &ModelSelection {
        &self.selection
    }

    pub(crate) fn belongs_to(&self, workspace: WorkspaceId, thread: ThreadId) -> bool {
        (self.workspace, self.thread) == (workspace, thread)
    }

    pub fn load(
        bytes: &[u8],
        workspace: WorkspaceId,
        thread: ThreadId,
    ) -> Result<Self, ChatModelSettingsError> {
        if bytes.len() > MAX_SETTINGS_BYTES {
            return Err(ChatModelSettingsError::InvalidData);
        }
        let stored: StoredSettings = serde_json::from_slice(bytes)
            .map_err(|_| ChatModelSettingsError::InvalidData)?;
        let settings = Self::try_from(stored)?;
        if !settings.belongs_to(workspace, thread) {
            return Err(ChatModelSettingsError::WrongChat);
        }
        Ok(settings)
    }

    pub fn encode(&self) -> Result<Vec<u8>, ChatModelSettingsError> {
        serde_json::to_vec(self).map_err(|_| ChatModelSettingsError::InvalidData)
    }
}

impl TryFrom<StoredSettings> for ChatModelSettings {
    type Error = ChatModelSettingsError;

    fn try_from(stored: StoredSettings) -> Result<Self, Self::Error> {
        if stored.version != FORMAT_VERSION {
            return Err(ChatModelSettingsError::UnsupportedVersion);
        }
        let provider = match stored.provider {
            StoredProvider::OpenAi => ProviderId::OpenAiResponses,
            StoredProvider::Claude => ProviderId::AnthropicMessages,
            StoredProvider::Gemini => ProviderId::GeminiGenerateContent,
            StoredProvider::Hyperclova => ProviderId::HyperClovaChatCompletions,
        };
        let selection = ModelSelection::for_provider(provider, stored.model)
            .map_err(|_| ChatModelSettingsError::InvalidData)?;
        Ok(Self::new(stored.workspace, stored.thread, selection))
    }
}

impl Serialize for ChatModelSettings {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let provider = match self.selection.provider() {
            ProviderId::OpenAiResponses => StoredProvider::OpenAi,
            ProviderId::AnthropicMessages => StoredProvider::Claude,
            ProviderId::GeminiGenerateContent => StoredProvider::Gemini,
            ProviderId::HyperClovaChatCompletions => StoredProvider::Hyperclova,
            ProviderId::OpenAiCompatibleLoopback(_) => {
                return Err(serde::ser::Error::custom("loopback settings are session-only"));
            }
        };
        StoredSettings {
            version: FORMAT_VERSION,
            workspace: self.workspace,
            thread: self.thread,
            provider,
            model: self.selection.name.clone(),
        }.serialize(serializer)
    }
}

/// In-memory approval for the exact chat and validated selection shown to the user.
pub struct ChatModelApproval(ChatModelSettings);

impl ChatModelApproval {
    pub fn from_user_approval(settings: &ChatModelSettings) -> Self {
        Self(settings.clone())
    }

    /// Consumes the grant after rechecking the active chat and its current settings.
    pub fn into_network_consent(self, current: &ChatModelSettings) -> Result<NetworkConsent, ModelFailure> {
        if self.0 != *current {
            return Err(ModelFailure::ConsentRequired);
        }
        Ok(NetworkConsent::from_user_approval(current.selection()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(workspace: u64, thread: u64) -> (WorkspaceId, ThreadId) {
        serde_json::from_value(serde_json::json!([workspace, thread])).unwrap()
    }

    #[test]
    fn restores_exact_provider_model_and_official_destination() {
        let (workspace, thread) = ids(1, 2);
        for selection in [
            ModelSelection::openai("gpt-synthetic".into()).unwrap(),
            ModelSelection::anthropic("claude-synthetic".into()).unwrap(),
            ModelSelection::gemini("gemini-synthetic".into()).unwrap(),
            ModelSelection::hyperclova("HCX-005".into()).unwrap(),
        ] {
            let settings = ChatModelSettings::new(workspace, thread, selection.clone());
            let stored = settings.encode().unwrap();
            let fields: serde_json::Value = serde_json::from_slice(&stored).unwrap();
            let fields = fields.as_object().unwrap();
            assert_eq!(fields.len(), 5);
            for name in ["version", "workspace", "thread", "provider", "model"] {
                assert!(fields.contains_key(name));
            }
            let restored = ChatModelSettings::load(&stored, workspace, thread).unwrap();
            assert_eq!(restored.selection(), &selection);
            assert_eq!(restored.selection().destination(), selection.destination());
        }
    }

    #[test]
    fn rejects_scope_and_selection_changes_after_approval() {
        let (workspace, thread) = ids(1, 2);
        let (other_workspace, other_thread) = ids(3, 4);
        let model = ModelSelection::openai("same-model".into()).unwrap();
        let approved = ChatModelSettings::new(workspace, thread, model.clone());
        let stored = approved.encode().unwrap();
        for (workspace, thread) in [(other_workspace, thread), (workspace, other_thread)] {
            assert_eq!(ChatModelSettings::load(&stored, workspace, thread).err(), Some(ChatModelSettingsError::WrongChat));
            let current = ChatModelSettings::new(workspace, thread, model.clone());
            assert_eq!(ChatModelApproval::from_user_approval(&approved).into_network_consent(&current).err(),
                Some(ModelFailure::ConsentRequired));
        }
        for selection in [
            ModelSelection::anthropic(model.name().into()).unwrap(),
            ModelSelection::openai("other-model".into()).unwrap(),
        ] {
            let current = ChatModelSettings::new(workspace, thread, selection);
            assert_eq!(ChatModelApproval::from_user_approval(&approved).into_network_consent(&current).err(),
                Some(ModelFailure::ConsentRequired));
        }
        let approval = ChatModelApproval::from_user_approval(&approved);
        let consent = approval.into_network_consent(&approved).unwrap();
        let request = super::super::GenerationRequest {
            selection: approved.selection(), prompt: "synthetic prompt", consent: Some(&consent),
        };
        assert_eq!(request.validate(model.provider()), Ok(()));
    }

    #[test]
    fn corrupt_settings_do_not_echo_input_or_accept_credentials_or_addresses() {
        use super::super::ApiKey;

        let (workspace, thread) = ids(1, 2);
        let settings = ChatModelSettings::new(workspace, thread, ModelSelection::openai("model".into()).unwrap());
        let stored = settings.encode().unwrap();
        let marker = "synthetic-secret-marker";
        let key = ApiKey::new(marker.to_owned()).unwrap();
        assert!(!format!("{key:?}").contains(marker));
        for (field, value, expected) in [
            ("api_key", serde_json::json!(marker), ChatModelSettingsError::InvalidData),
            ("endpoint", serde_json::json!("https://example.invalid"), ChatModelSettingsError::InvalidData),
            ("model", serde_json::json!("https://example.invalid"), ChatModelSettingsError::InvalidData),
            ("provider", serde_json::json!(marker), ChatModelSettingsError::InvalidData),
            ("version", serde_json::json!(2), ChatModelSettingsError::UnsupportedVersion),
        ] {
            let mut data: serde_json::Value = serde_json::from_slice(&stored).unwrap();
            data[field] = value;
            let bytes = serde_json::to_vec(&data).unwrap();
            let error = ChatModelSettings::load(&bytes, workspace, thread).err().unwrap();
            assert_eq!(error, expected);
            assert!(!format!("{error} {error:?}").contains(marker));
        }
        for corrupt in [&stored[..stored.len() - 1], &vec![b' '; MAX_SETTINGS_BYTES + 1]] {
            assert_eq!(ChatModelSettings::load(corrupt, workspace, thread).err(),
                Some(ChatModelSettingsError::InvalidData));
        }
    }
}
