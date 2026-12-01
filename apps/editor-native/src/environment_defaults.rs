//! Every persisted environment setting of the native editor: its default, how
//! long a changed value lives, and what the repository documents about the
//! same setting in Hancom Office Hangul 2024.
//!
//! Only two Hangul behaviours are documented in the repository, both from
//! Hancom's help: environment options are application-wide defaults for many
//! documents, and new-document defaults survive a restart without being
//! applied to existing documents. Everything else is listed as not measured,
//! with the transition from `docs/25-hangul-parity-and-state-plan.md` that
//! measures it (`scripts/Measure-HangulEnvironmentDefaults.ps1`).

use crate::view_preferences::ViewPreferences;

/// How long a changed value lives.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SettingLifetime {
    /// One value for the Windows profile: every workspace, window and document
    /// uses it, and it survives a restart.
    Profile,
    /// One value per workspace and document file; it survives a restart.
    Document,
}

impl SettingLifetime {
    pub fn key(self) -> &'static str {
        match self {
            Self::Profile => "profile",
            Self::Document => "document",
        }
    }
}

/// What the repository records about the matching Hangul 2024 setting.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HangulReference {
    /// The lifetime is stated in Hancom's help, as cited by the parity plan.
    /// The value itself has not been measured.
    DocumentedLifetime { lifetime: SettingLifetime, source: &'static str },
    /// Neither the default nor the lifetime has been measured.
    NotMeasured,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EnvironmentSetting {
    /// Stable identifier used by the measurement sheet.
    pub key: &'static str,
    pub label: &'static str,
    /// The file under `Jueony\ViewPreferences` (or the named profile area).
    pub file: &'static str,
    pub lifetime: SettingLifetime,
    /// The value used until the user changes it.
    pub default: &'static str,
    pub hangul: HangulReference,
    /// Parity-plan transitions that observe this setting in Hangul.
    pub transitions: &'static [&'static str],
}

const ENVIRONMENT_OPTIONS: &str = "https://help.hancom.com/hoffice130/ko-KR/Hwp/file/options/options.htm";
const NEW_DOCUMENT_OPTIONS: &str = "https://help.hancom.com/hoffice130/ko-KR/Hwp/file/options/options(newpaper).htm";
const NEW_TAB_TEMPLATE: &str = "https://help.hancom.com/hoffice130/ko-KR/Hwp/file/new_tab.htm";

/// Startup view used for new windows, new documents and opened files.
pub const STARTUP_VIEW: ViewPreferences = ViewPreferences::FitPage;
/// Numeric zoom accepted for the startup view and document views.
pub const ZOOM_PERCENT_RANGE: (u16, u16) = (15, 300);
/// Paths kept in the recent documents list.
pub const RECENT_DOCUMENTS: usize = 10;

pub const SETTINGS: &[EnvironmentSetting] = &[
    EnvironmentSetting {
        key: "new-document.paper",
        label: "새 문서 용지·여백",
        file: "new-document-defaults.json",
        lifetime: SettingLifetime::Profile,
        default: "엔진 빈 문서(A4 세로)",
        hangul: HangulReference::DocumentedLifetime { lifetime: SettingLifetime::Profile, source: NEW_DOCUMENT_OPTIONS },
        transitions: &["T02", "T03", "T05"],
    },
    EnvironmentSetting {
        key: "new-document.fonts",
        label: "새 문서 언어별 글꼴 7개",
        file: "new-document-defaults.json",
        lifetime: SettingLifetime::Profile,
        default: "엔진 빈 문서의 글꼴",
        hangul: HangulReference::DocumentedLifetime { lifetime: SettingLifetime::Profile, source: NEW_TAB_TEMPLATE },
        transitions: &["T02", "T03", "T05"],
    },
    EnvironmentSetting {
        key: "view.startup",
        label: "시작 보기(맞춤·배율)",
        file: "view-preferences.json",
        lifetime: SettingLifetime::Profile,
        default: "쪽 맞춤",
        hangul: HangulReference::NotMeasured,
        transitions: &["T05", "T13"],
    },
    EnvironmentSetting {
        key: "view.document",
        label: "문서별 배율·스크롤·선택",
        file: "document-view-<업무·경로 해시>.json",
        lifetime: SettingLifetime::Document,
        default: "시작 보기",
        hangul: HangulReference::NotMeasured,
        transitions: &["T04", "T05"],
    },
    EnvironmentSetting {
        key: "recovery.auto-save",
        label: "자동 복구 저장(주기·쉴 때)",
        file: "auto-recovery.json",
        lifetime: SettingLifetime::Profile,
        default: "켜짐 · 쉴 때 3초 · 주기 없음",
        hangul: HangulReference::NotMeasured,
        transitions: &["T05", "T07"],
    },
    EnvironmentSetting {
        key: "fonts.recent",
        label: "최근 글꼴 표시·개수",
        file: "recent-fonts.json",
        lifetime: SettingLifetime::Profile,
        default: "표시 · 5개",
        hangul: HangulReference::NotMeasured,
        transitions: &["T01", "T05"],
    },
    EnvironmentSetting {
        key: "fonts.representative",
        label: "대표 글꼴 7개 언어",
        file: "representative-fonts.json",
        lifetime: SettingLifetime::Profile,
        default: "없음",
        hangul: HangulReference::NotMeasured,
        transitions: &["T01", "T05"],
    },
    EnvironmentSetting {
        key: "insert.date-time-format",
        label: "날짜·시간 넣기 형식",
        file: "calendar-format.json",
        lifetime: SettingLifetime::Profile,
        default: "date-dots",
        hangul: HangulReference::NotMeasured,
        transitions: &["T01", "T05"],
    },
    EnvironmentSetting {
        key: "insert.common-snippets",
        label: "상용구",
        file: "common-snippets.json",
        lifetime: SettingLifetime::Profile,
        default: "없음",
        hangul: HangulReference::NotMeasured,
        transitions: &["T05", "T15"],
    },
    EnvironmentSetting {
        key: "style.shortcuts",
        label: "스타일 단축키",
        file: "document-view-<업무·경로 해시>.style-shortcuts.json",
        lifetime: SettingLifetime::Document,
        default: "없음",
        hangul: HangulReference::NotMeasured,
        transitions: &["T03", "T05"],
    },
    EnvironmentSetting {
        key: "window.placement",
        label: "편집 창 위치·크기·최대화",
        file: "window-placement-v1.json",
        lifetime: SettingLifetime::Profile,
        default: "화면 작업 영역 안의 시작 크기",
        hangul: HangulReference::NotMeasured,
        transitions: &["T05", "T13"],
    },
    EnvironmentSetting {
        key: "view.workspace-pane",
        label: "업무 패널 표시",
        file: "workspace-pane-v1.json",
        lifetime: SettingLifetime::Profile,
        default: "숨김",
        hangul: HangulReference::NotMeasured,
        transitions: &["T05", "T12"],
    },
    EnvironmentSetting {
        key: "files.recent-documents",
        label: "최근 문서",
        file: "RecentDocuments\\recent-documents.json",
        lifetime: SettingLifetime::Profile,
        default: "최대 10개",
        hangul: HangulReference::NotMeasured,
        transitions: &["T05", "T09"],
    },
];

pub fn setting(key: &str) -> Option<&'static EnvironmentSetting> {
    SETTINGS.iter().find(|setting| setting.key == key)
}

/// Settings whose Hangul 2024 default or lifetime still needs a measurement.
pub fn unmeasured() -> impl Iterator<Item = &'static EnvironmentSetting> {
    SETTINGS.iter().filter(|setting| setting.hangul == HangulReference::NotMeasured)
}

/// Settings whose native lifetime differs from the documented Hangul lifetime.
pub fn documented_lifetime_conflicts() -> impl Iterator<Item = &'static EnvironmentSetting> {
    SETTINGS.iter().filter(|setting| match setting.hangul {
        HangulReference::DocumentedLifetime { lifetime, .. } => lifetime != setting.lifetime,
        HangulReference::NotMeasured => false,
    })
}

/// The help page that states the general rule for environment options.
pub const fn environment_options_source() -> &'static str {
    ENVIRONMENT_OPTIONS
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view_preferences::{
        AutoRecoverySchedule, CalendarStampFormat, NewDocumentDefaults, ViewPreferencesStore, ZoomPercent,
        recent_fonts::{self, RecentFonts},
    };

    const TRANSITIONS: [&str; 16] = [
        "T01", "T02", "T03", "T04", "T05", "T06", "T07", "T08", "T09", "T10", "T11", "T12", "T13", "T14", "T15", "T16",
    ];

    #[test]
    fn n017_settings_are_unique_and_name_a_measurement_transition() {
        for (index, setting) in SETTINGS.iter().enumerate() {
            assert!(SETTINGS[..index].iter().all(|other| other.key != setting.key), "{}", setting.key);
            assert!(!setting.transitions.is_empty(), "{}", setting.key);
            assert!(setting.transitions.iter().all(|id| TRANSITIONS.contains(id)), "{}", setting.key);
        }
        assert!(unmeasured().count() > 0);
        assert_eq!(setting("view.startup").map(|value| value.key), Some("view.startup"));
        assert!(setting("unknown").is_none());
        assert!(environment_options_source().starts_with("https://help.hancom.com/"));
    }

    #[test]
    fn n017_documented_hangul_lifetimes_match_the_native_scope() {
        assert_eq!(documented_lifetime_conflicts().map(|setting| setting.key).collect::<Vec<_>>(), Vec::<&str>::new());
        let documented: Vec<_> = SETTINGS.iter()
            .filter(|setting| matches!(setting.hangul, HangulReference::DocumentedLifetime { .. }))
            .map(|setting| setting.key).collect();
        assert_eq!(documented, ["new-document.paper", "new-document.fonts"]);
    }

    #[test]
    fn n017_listed_defaults_are_the_values_the_stores_use() {
        assert_eq!(STARTUP_VIEW, ViewPreferences::FitPage);
        let (min, max) = ZOOM_PERCENT_RANGE;
        assert!(ZoomPercent::new(min).is_some() && ZoomPercent::new(max).is_some());
        assert!(ZoomPercent::new(min - 1).is_none() && ZoomPercent::new(max + 1).is_none());

        let recovery = AutoRecoverySchedule::DEFAULT;
        assert!(recovery.enabled());
        assert_eq!((recovery.periodic_minutes(), recovery.idle_seconds()), (None, Some(3)));

        let fonts = RecentFonts::default();
        assert!(fonts.shown);
        assert_eq!(fonts.count, recent_fonts::LIMIT);
        assert_eq!(recent_fonts::LIMIT, 5);
        assert_eq!(CalendarStampFormat::default(), CalendarStampFormat::DateDots);
        assert_eq!(serde_json::to_value(CalendarStampFormat::default()).unwrap(), "date-dots");
        assert_eq!(NewDocumentDefaults::default(), NewDocumentDefaults { paper: None, font_ids: None });
    }

    /// Hancom's help: new-document defaults are kept for every later document
    /// and survive a restart, and opening a document never rewrites them.
    #[test]
    fn n017_new_document_defaults_live_in_the_profile_and_reading_them_creates_nothing() {
        let scratch = tempfile::tempdir().unwrap();
        let profile = ViewPreferencesStore::open(scratch.path()).unwrap();
        assert_eq!(profile.load_new_document_defaults().unwrap(), NewDocumentDefaults::default());
        assert_eq!(profile.load().unwrap().value(), None);
        assert_eq!(std::fs::read_dir(scratch.path()).unwrap().count(), 0);

        let setting = profile.load_new_document_defaults_setting().unwrap();
        // Saving checks each language slot against the blank template's faces,
        // so take declared faces, another one than the template's where it exists.
        let choices = crate::view_preferences::new_document_font_choices().unwrap();
        let fonts = Some(std::array::from_fn(|language| {
            let template = choices.template[language];
            choices.by_language[language].iter().map(|(id, _)| *id).find(|id| *id != template).unwrap_or(template)
        }));
        profile.save_new_document_defaults_if_current(&setting, NewDocumentDefaults { paper: None, font_ids: fonts }).unwrap();
        let file = scratch.path().join(setting_file("new-document.fonts"));
        let saved = std::fs::read(&file).unwrap();
        // A second handle on the same profile, as after a restart, reads the same value.
        let reopened = ViewPreferencesStore::open(scratch.path()).unwrap();
        assert_eq!(reopened.load_new_document_defaults().unwrap().font_ids, fonts);
        assert_eq!(std::fs::read(&file).unwrap(), saved);

        // A document's own view store has no new-document defaults to read or change.
        let mut workspaces = crate::workspaces::WorkspaceStore::open(scratch.path()).unwrap();
        workspaces.apply(crate::workspaces::WorkspaceCommand::CreateWorkspace { name: "환경 수명" }).unwrap();
        let workspace = workspaces.state().active_workspace().unwrap();
        let existing = scratch.path().join("existing.hwpx");
        std::fs::write(&existing, b"synthetic existing document").unwrap();
        let document = ViewPreferencesStore::open_document(scratch.path(), workspace, &existing).unwrap();
        assert!(matches!(document.load_new_document_defaults_setting(),
            Err(crate::view_preferences::ViewPreferencesError::InvalidEntry)));
        assert_eq!(std::fs::read(&existing).unwrap(), b"synthetic existing document");
        assert_eq!(std::fs::read(&file).unwrap(), saved);
    }

    fn setting_file(key: &str) -> &'static str {
        setting(key).unwrap().file
    }
}
