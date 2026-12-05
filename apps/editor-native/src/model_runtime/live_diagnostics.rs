//! Failure classes and response metadata for account verification runs.
//!
//! A product request reports a typed `ModelFailure`. A person verifying a
//! real account needs one more level: was the key refused, is the account not allowed to use
//! this model, did the quota run out, is the model name wrong, or did the network never reach
//! the provider. This module answers that from the failure and the observed HTTP status.
use super::ModelFailure;
pub use super::winhttp::response_observation::{
    ResponseObservation, observe_request_headers, observe_responses, take_response_observation,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FailureClass {
    /// The provider did not accept the credential (HTTP 401).
    AuthenticationFailed,
    /// The credential is known but may not use this model, project, region or address (HTTP 403).
    PermissionDenied,
    /// The request or billing quota is exhausted (HTTP 429 or 402).
    QuotaExceeded,
    /// The provider has no model or route with this name (HTTP 404).
    ModelNotFound,
    /// Name resolution, connection or TLS failed, so nothing reached the provider.
    NetworkBlocked,
    TimedOut,
    Cancelled,
    /// The provider answered with a server-side failure.
    ProviderUnavailable,
    /// The provider refused the request for another reason.
    RequestRejected,
    /// A reply arrived but could not be used.
    InvalidResponse,
    /// The request was stopped locally before any network use.
    LocalConfiguration,
}

impl FailureClass {
    /// A stable identifier for evidence files.
    pub fn label(self) -> &'static str {
        match self {
            Self::AuthenticationFailed => "authentication_failed",
            Self::PermissionDenied => "permission_denied",
            Self::QuotaExceeded => "quota_exceeded",
            Self::ModelNotFound => "model_not_found",
            Self::NetworkBlocked => "network_blocked",
            Self::TimedOut => "timed_out",
            Self::Cancelled => "cancelled",
            Self::ProviderUnavailable => "provider_unavailable",
            Self::RequestRejected => "request_rejected",
            Self::InvalidResponse => "invalid_response",
            Self::LocalConfiguration => "local_configuration",
        }
    }

    /// What the person running the verification should check next.
    pub fn guidance(self) -> &'static str {
        match self {
            Self::AuthenticationFailed => "키가 맞는지, 폐기되거나 만료되지 않았는지 확인하세요.",
            Self::PermissionDenied => "계정·프로젝트에 이 모델 사용 권한이 있는지, 허용 IP나 지역 제한이 있는지 확인하세요.",
            Self::QuotaExceeded => "요청 한도와 결제 상태를 확인한 뒤 시간을 두고 다시 실행하세요.",
            Self::ModelNotFound => "모델 이름이 이 계정에서 제공되는 정확한 ID인지 확인하세요.",
            Self::NetworkBlocked => "이 PC에서 공급자 주소로 나가는 DNS·방화벽·프록시·TLS 검사를 확인하세요.",
            Self::TimedOut => "망 지연이나 차단 여부를 확인하고 다시 실행하세요.",
            Self::Cancelled => "요청을 취소했습니다.",
            Self::ProviderUnavailable => "공급자 장애일 수 있습니다. 잠시 뒤 다시 실행하세요.",
            Self::RequestRejected => "요청 형식이나 모델 지원 범위를 공급자 문서와 대조하세요.",
            Self::InvalidResponse => "응답 형식이 어댑터 계약과 다릅니다. 모델과 API 버전을 확인하세요.",
            Self::LocalConfiguration => "모델 이름, 키 형식, 전송 승인 등 로컬 입력을 확인하세요.",
        }
    }
}

/// Classifies a failed request. `http_status` comes from an enabled `ResponseObservation`.
/// It separates a refused key from a denied permission, which the product failure merges.
pub fn classify_failure(failure: ModelFailure, http_status: Option<u16>) -> FailureClass {
    use ModelFailure::*;
    match failure {
        Cancelled => FailureClass::Cancelled,
        TimedOut => FailureClass::TimedOut,
        Authentication => match http_status {
            Some(403) => FailureClass::PermissionDenied,
            _ => FailureClass::AuthenticationFailed,
        },
        RateLimited => FailureClass::QuotaExceeded,
        HttpStatus(status) => classify_http_status(status),
        // HyperCLOVA X reports a five-digit status whose first three digits follow HTTP.
        ProviderStatus(code) => match u16::try_from(code / 100) {
            Ok(status) if (100..=599).contains(&status) && code <= 59_999 => classify_http_status(status),
            _ => FailureClass::RequestRejected,
        },
        Transport(_) => FailureClass::NetworkBlocked,
        ResponseTooLarge | EmptyResponse | InvalidResponse | Incomplete | Refused => FailureClass::InvalidResponse,
        InvalidModel | InvalidCredential | ConsentRequired | ReferenceApprovalMismatch
            | ReferenceDataUnsupported | InvalidReferenceData | InvalidPrompt | InvalidTimeout | AccountUnsupported => {
            FailureClass::LocalConfiguration
        }
    }
}

/// Classifies with everything a verification run observed. A provider code inside a successful
/// reply decides first, and a model or prompt refused after the provider answered is the
/// provider's decision rather than a local input error.
pub fn classify_observed(failure: ModelFailure, observation: Option<&ResponseObservation>) -> FailureClass {
    let status = observation.and_then(|observed| observed.http_status);
    let code = observation.and_then(|observed| observed.provider_code.as_deref())
        .and_then(|code| code.parse::<u32>().ok());
    match (code, failure) {
        (Some(40100..=40199), _) => FailureClass::AuthenticationFailed,
        (Some(40300..=40399), _) => FailureClass::PermissionDenied,
        (Some(40080 | 40082 | 40084), _) => FailureClass::ModelNotFound,
        (Some(42900..=42999), _) => FailureClass::QuotaExceeded,
        (Some(50000..=59999), _) => FailureClass::ProviderUnavailable,
        (_, ModelFailure::InvalidModel) if status.is_some() => FailureClass::ModelNotFound,
        (_, ModelFailure::InvalidPrompt) if status.is_some() => FailureClass::RequestRejected,
        _ => classify_failure(failure, status),
    }
}

fn classify_http_status(status: u16) -> FailureClass {
    match status {
        401 => FailureClass::AuthenticationFailed,
        403 => FailureClass::PermissionDenied,
        402 | 429 => FailureClass::QuotaExceeded,
        404 => FailureClass::ModelNotFound,
        408 | 504 => FailureClass::TimedOut,
        500..=599 => FailureClass::ProviderUnavailable,
        _ => FailureClass::RequestRejected,
    }
}

/// Names the WinHTTP condition behind a transport failure, for evidence files.
pub fn transport_reason(code: u32) -> &'static str {
    match code {
        12002 => "timeout",
        12007 => "name_not_resolved",
        12029 => "cannot_connect",
        12030 => "connection_reset",
        12152 => "invalid_server_response",
        12157 => "secure_channel_error",
        12175 => "tls_failure",
        _ => "other_transport_error",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refused_key_denied_permission_quota_and_unknown_model_are_distinct() {
        use FailureClass::*;
        for (failure, status, expected) in [
            (ModelFailure::Authentication, Some(401), AuthenticationFailed),
            (ModelFailure::Authentication, Some(403), PermissionDenied),
            (ModelFailure::Authentication, None, AuthenticationFailed),
            (ModelFailure::RateLimited, Some(429), QuotaExceeded),
            (ModelFailure::HttpStatus(402), Some(402), QuotaExceeded),
            (ModelFailure::HttpStatus(404), Some(404), ModelNotFound),
            (ModelFailure::HttpStatus(400), Some(400), RequestRejected),
            (ModelFailure::HttpStatus(307), Some(307), RequestRejected),
            (ModelFailure::HttpStatus(500), Some(500), ProviderUnavailable),
            (ModelFailure::HttpStatus(529), Some(529), ProviderUnavailable),
            (ModelFailure::HttpStatus(504), Some(504), TimedOut),
            (ModelFailure::ProviderStatus(40400), Some(404), ModelNotFound),
            (ModelFailure::ProviderStatus(50000), Some(500), ProviderUnavailable),
            (ModelFailure::ProviderStatus(40001), Some(400), RequestRejected),
            (ModelFailure::ProviderStatus(7), None, RequestRejected),
            (ModelFailure::ProviderStatus(4_040_000), None, RequestRejected),
        ] {
            assert_eq!(classify_failure(failure, status), expected, "{failure:?} {status:?}");
        }
    }

    #[test]
    fn network_local_and_reply_failures_never_look_like_account_failures() {
        use FailureClass::*;
        for code in [12007, 12029, 12030, 12175, 5] {
            assert_eq!(classify_failure(ModelFailure::Transport(code), None), NetworkBlocked);
        }
        assert_eq!(classify_failure(ModelFailure::TimedOut, None), TimedOut);
        assert_eq!(classify_failure(ModelFailure::Cancelled, None), Cancelled);
        for failure in [
            ModelFailure::ResponseTooLarge, ModelFailure::EmptyResponse, ModelFailure::InvalidResponse,
            ModelFailure::Incomplete, ModelFailure::Refused,
        ] {
            assert_eq!(classify_failure(failure, Some(200)), InvalidResponse);
        }
        for failure in [
            ModelFailure::InvalidModel, ModelFailure::InvalidCredential, ModelFailure::ConsentRequired,
            ModelFailure::ReferenceApprovalMismatch, ModelFailure::ReferenceDataUnsupported,
            ModelFailure::InvalidReferenceData, ModelFailure::InvalidPrompt, ModelFailure::InvalidTimeout,
        ] {
            assert_eq!(classify_failure(failure, None), LocalConfiguration);
        }
    }

    #[test]
    fn n028_provider_codes_and_answered_refusals_are_classified_from_the_observation() {
        use FailureClass::*;
        let answered = |code: Option<&str>| ResponseObservation {
            http_status: Some(200), provider_code: code.map(str::to_owned), ..ResponseObservation::default()
        };
        for (failure, code, expected) in [
            (ModelFailure::Authentication, Some("40100"), AuthenticationFailed),
            (ModelFailure::Authentication, Some("40300"), PermissionDenied),
            (ModelFailure::InvalidModel, Some("40084"), ModelNotFound),
            (ModelFailure::RateLimited, Some("42901"), QuotaExceeded),
            (ModelFailure::ProviderStatus(50000), Some("50000"), ProviderUnavailable),
            (ModelFailure::InvalidModel, None, ModelNotFound),
            (ModelFailure::InvalidPrompt, None, RequestRejected),
            (ModelFailure::Refused, None, InvalidResponse),
        ] {
            assert_eq!(classify_observed(failure, Some(&answered(code))), expected, "{failure:?} {code:?}");
        }
        // Without an answer the same failures are local, and the plain classifier is unchanged.
        assert_eq!(classify_observed(ModelFailure::InvalidModel, None), LocalConfiguration);
        assert_eq!(classify_observed(ModelFailure::InvalidPrompt, None), LocalConfiguration);
        let forbidden = ResponseObservation { http_status: Some(403), ..ResponseObservation::default() };
        assert_eq!(classify_observed(ModelFailure::Authentication, Some(&forbidden)), PermissionDenied);
        assert_eq!(classify_observed(ModelFailure::Transport(12029), None), NetworkBlocked);
    }

    #[test]
    fn labels_are_unique_and_every_class_has_guidance() {
        use FailureClass::*;
        let classes = [
            AuthenticationFailed, PermissionDenied, QuotaExceeded, ModelNotFound, NetworkBlocked, TimedOut,
            Cancelled, ProviderUnavailable, RequestRejected, InvalidResponse, LocalConfiguration,
        ];
        let mut labels: Vec<_> = classes.iter().map(|class| class.label()).collect();
        labels.sort_unstable();
        labels.dedup();
        assert_eq!(labels.len(), classes.len());
        assert!(classes.iter().all(|class| !class.guidance().is_empty()));
        assert_eq!(transport_reason(12007), "name_not_resolved");
        assert_eq!(transport_reason(12175), "tls_failure");
        assert_eq!(transport_reason(1), "other_transport_error");
    }
}
