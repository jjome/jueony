//! Profile glue between the model key folder and a connected Google account.
use jueony_editor_native::model_runtime::{
    ApiKey, Cancellation,
    google_account::{GoogleDesktopRegistration, stored_access},
    institutional_policy::POLICY_PATH_VARIABLE,
    model_credentials::google_account_store::GoogleAccountStore,
};
use std::path::Path;

/// Account connection contacts Google's sign-in servers, which an institutional transfer
/// policy cannot list. A configured policy therefore turns the connection off.
pub(crate) fn institution_policy_configured() -> bool {
    std::env::var_os(POLICY_PATH_VARIABLE).is_some()
}

/// The bearer credential of the connected account for a Gemini request, when one is stored
/// for the configured desktop registration. A lapsed lease is renewed once before returning.
pub(crate) fn saved_access(directory: &Path) -> Result<Option<ApiKey>, Box<dyn std::error::Error>> {
    let Some(registration) = GoogleDesktopRegistration::configured()? else { return Ok(None) };
    let store = GoogleAccountStore::open(directory)?;
    Ok(stored_access(&store, &registration, institution_policy_configured(), &Cancellation::default())?)
}
