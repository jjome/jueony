//! Read-only check of launcher-supplied Google desktop registration metadata.

pub(super) const GEMINI_OAUTH_DESTINATION: &str = "https://generativelanguage.googleapis.com/v1beta";
const REGISTRATION_DESTINATIONS: [&str; 4] = [
    "https://accounts.google.com/o/oauth2/v2/auth",
    "https://oauth2.googleapis.com/token",
    "https://oauth2.googleapis.com/revoke",
    GEMINI_OAUTH_DESTINATION,
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum RegistrationUnavailable {
    Offline,
    MissingConfiguration,
    InvalidConfiguration,
    ProjectMismatch,
    DestinationDenied,
}

/// A locally checked ID and quota project. This value grants no account access.
pub(super) struct ConfirmedDesktopRegistration<'a> {
    client_id: &'a str,
    project: &'a str,
}

impl<'a> ConfirmedDesktopRegistration<'a> {
    pub(super) fn client_id(&self) -> &'a str {
        self.client_id
    }

    pub(super) fn project(&self) -> &'a str {
        self.project
    }

    #[cfg(test)]
    fn matches(&self, client_id: &str, project: &str) -> bool {
        self.client_id == client_id && self.project == project
    }
}

/// The caller supplies explicit launcher configuration and a local destination
/// policy decision. This check does not load credentials or start a connection.
pub(super) fn check_desktop_registration<'a>(
    configured: Option<(&'a str, &'a str)>,
    selected_project: &str,
    selected_destination: &str,
    institution_offline: bool,
    allows_destination: impl FnMut(&'static str) -> bool,
) -> Result<ConfirmedDesktopRegistration<'a>, RegistrationUnavailable> {
    if institution_offline {
        return Err(RegistrationUnavailable::Offline);
    }
    let (client_id, project) = configured.ok_or(RegistrationUnavailable::MissingConfiguration)?;
    if !valid_client_id(client_id) || !valid_project(project) || !valid_project(selected_project) {
        return Err(RegistrationUnavailable::InvalidConfiguration);
    }
    if project != selected_project {
        return Err(RegistrationUnavailable::ProjectMismatch);
    }
    if selected_destination != GEMINI_OAUTH_DESTINATION
        || !REGISTRATION_DESTINATIONS.into_iter().all(allows_destination)
    {
        return Err(RegistrationUnavailable::DestinationDenied);
    }
    Ok(ConfirmedDesktopRegistration { client_id, project })
}

fn valid_client_id(client_id: &str) -> bool {
    client_id.strip_suffix(".apps.googleusercontent.com").is_some_and(|prefix| {
        (1..=128).contains(&prefix.len())
            && prefix.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    })
}

fn valid_project(project: &str) -> bool {
    let bytes = project.as_bytes();
    (6..=30).contains(&bytes.len())
        && bytes[0].is_ascii_lowercase()
        && (bytes[bytes.len() - 1].is_ascii_lowercase() || bytes[bytes.len() - 1].is_ascii_digit())
        && bytes.iter().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-')
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLIENT_ID: &str = "synthetic-desktop.apps.googleusercontent.com";
    const PROJECT: &str = "synthetic-quota";

    #[test]
    fn desktop_registration_confirms_only_the_configured_pair_and_fixed_destinations() {
        let mut reviewed = Vec::new();
        let checked = check_desktop_registration(Some((CLIENT_ID, PROJECT)), PROJECT, GEMINI_OAUTH_DESTINATION,
            false, |destination| { reviewed.push(destination); true }).unwrap();
        assert!(checked.matches(CLIENT_ID, PROJECT));
        assert!(!checked.matches("other-desktop.apps.googleusercontent.com", PROJECT));
        assert!(!checked.matches(CLIENT_ID, "other-quota"));
        assert_eq!(reviewed.as_slice(), &REGISTRATION_DESTINATIONS);
    }

    #[test]
    fn desktop_registration_rejects_missing_invalid_mismatched_and_offline_before_policy() {
        use RegistrationUnavailable::*;
        for (configuration, selected_project, offline, expected) in [
            (None, PROJECT, false, MissingConfiguration),
            (Some(("synthetic&client.apps.googleusercontent.com", PROJECT)), PROJECT, false, InvalidConfiguration),
            (Some((CLIENT_ID, "bad-")), PROJECT, false, InvalidConfiguration),
            (Some((CLIENT_ID, PROJECT)), "bad/selection", false, InvalidConfiguration),
            (Some((CLIENT_ID, PROJECT)), "other-quota", false, ProjectMismatch),
            (Some((CLIENT_ID, PROJECT)), PROJECT, true, Offline),
        ] {
            let result = check_desktop_registration(configuration, selected_project, GEMINI_OAUTH_DESTINATION,
                offline, |_| panic!("destination policy must not run"));
            assert_eq!(result.err(), Some(expected));
        }
    }

    #[test]
    fn desktop_registration_rejects_a_changed_destination_or_any_denied_fixed_route() {
        let result = check_desktop_registration(Some((CLIENT_ID, PROJECT)), PROJECT,
            "https://generativelanguage.googleapis.com/v1beta/models", false,
            |_| panic!("unexpected selection must not be sent to policy"));
        assert_eq!(result.err(), Some(RegistrationUnavailable::DestinationDenied));
        for denied in REGISTRATION_DESTINATIONS {
            let result = check_desktop_registration(Some((CLIENT_ID, PROJECT)), PROJECT, GEMINI_OAUTH_DESTINATION,
                false, |destination| destination != denied);
            assert_eq!(result.err(), Some(RegistrationUnavailable::DestinationDenied));
        }
    }
}
