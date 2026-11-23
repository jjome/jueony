use jueony_editor_native::model_runtime::{
    ApiKey, Cancellation, GenerationOutcome, GenerationRequest, ModelFailure, ModelSelection, NetworkConsent,
    OpenAiResponses, ProviderId, ProviderPort, model_credentials::CredentialStore,
};
use crate::profile_directory::{ProfileArea, ProfileDirectory};
use std::io;
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

const REQUEST_TIMEOUT: Duration = Duration::from_secs(60);

type ModelResult = Result<GenerationOutcome, ModelFailure>;

pub(crate) fn load_saved_key() -> Result<Option<ApiKey>, Box<dyn std::error::Error>> {
    let location = ProfileDirectory::for_current_user(ProfileArea::ModelCredentials)?;
    let Some(directory) = location.existing()? else { return Ok(None) };
    let key = CredentialStore::open(&directory)?.get(ProviderId::OpenAiResponses)?;
    Ok(key)
}

pub(crate) fn remember_key(key: &ApiKey) -> Result<(), Box<dyn std::error::Error>> {
    let location = ProfileDirectory::for_current_user(ProfileArea::ModelCredentials)?;
    let directory = location.ensure()?;
    CredentialStore::open(&directory)?.set(ProviderId::OpenAiResponses, key)?;
    Ok(())
}

pub(crate) struct ModelJob {
    cancellation: Cancellation,
    thread: JoinHandle<ModelResult>,
}

impl ModelJob {
    pub(crate) fn spawn(
        selection: ModelSelection,
        prompt: String,
        consent: NetworkConsent,
        key: Arc<ApiKey>,
    ) -> io::Result<Self> {
        Self::spawn_with(OpenAiResponses::new(), selection, prompt, consent, key)
    }

    fn spawn_with(
        provider: impl ProviderPort + Send + 'static,
        selection: ModelSelection,
        prompt: String,
        consent: NetworkConsent,
        key: Arc<ApiKey>,
    ) -> io::Result<Self> {
        let cancellation = Cancellation::default();
        let interrupt = cancellation.clone();
        let thread = thread::Builder::new().name("jueony-model-request".into()).spawn(move || {
            let request = GenerationRequest { selection: &selection, prompt: &prompt, consent: Some(&consent) };
            provider.generate(request, &key, &interrupt, REQUEST_TIMEOUT)
        })?;
        Ok(Self { cancellation, thread })
    }

    pub(crate) fn cancel(&self) {
        self.cancellation.cancel();
    }

    pub(crate) fn is_finished(&self) -> bool {
        self.thread.is_finished()
    }

    pub(crate) fn finish(self) -> thread::Result<ModelResult> {
        self.thread.join()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct SyntheticProvider(std::thread::ThreadId);

    impl ProviderPort for SyntheticProvider {
        fn generate(
            &self,
            request: GenerationRequest<'_>,
            _: &ApiKey,
            _: &Cancellation,
            timeout: Duration,
        ) -> ModelResult {
            assert_ne!(thread::current().id(), self.0);
            assert_eq!(request.selection.name(), "synthetic-model");
            assert_eq!(request.prompt, "사용자가 입력한 문장");
            assert!(request.consent.is_some());
            assert_eq!(timeout, REQUEST_TIMEOUT);
            Ok(GenerationOutcome { selection: request.selection.clone(), text: "합성 결과".into() })
        }
    }

    #[test]
    fn generation_runs_off_the_window_thread_with_only_the_approved_prompt() {
        let model = ModelSelection::openai("synthetic-model".into()).unwrap();
        let consent = NetworkConsent::from_user_approval(&model);
        let key = Arc::new(ApiKey::new("synthetic-key".into()).unwrap());
        let result = ModelJob::spawn_with(
            SyntheticProvider(thread::current().id()), model, "사용자가 입력한 문장".into(), consent, key,
        ).unwrap().finish().unwrap().unwrap();
        assert_eq!(result.text, "합성 결과");
    }
}
