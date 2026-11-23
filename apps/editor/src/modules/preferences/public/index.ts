export type { PageDefaults, DocumentDefaults, DocumentFitMode, DocumentViewState, BodyCaret, PreferenceErrorCode, PreferencesRefresh, ViewRestoreResult } from './contracts.ts';
export { PreferenceStorageError } from './contracts.ts';
export { createNavigationHistory } from '../domain/navigation-history.ts';
export type { PreferenceStorage, PreferencesPersistenceOptions, HostLayout, HostLayoutRepository } from '../ports/storage.ts';
export type { DocumentViewport, DocumentViewAdapterOptions } from '../ports/viewport.ts';
export { preferenceChangedPaths } from '../domain/merge.ts';
export { defaultDocumentDefaults, validateDocumentDefaults } from '../domain/document-defaults.ts';
export { validateDocumentView, validateBodyCaret } from '../domain/document-view.ts';
export type {SessionCursor, SessionPoint, SessionCellPath, CellBlockBookmark, HeaderFooterBookmark, FootnoteBookmark, EndnotePoint, EndnoteRestoreTarget, EndnoteSelectionBookmark, ObjectSelectionBookmark, ObjectSelectionEntry, RestorableObjectRef, RestorableObjectType, RootClickHereFieldSelectionBookmarkN016} from './contracts.ts';
export {validateSessionCursor} from '../domain/session-cursor.ts';
export type {PartialClickHereFieldBookmark} from './contracts.ts';
export {validatePartialClickHereFieldBookmark} from '../domain/partial-clickhere-bookmark.ts';
export {parseSingleEquationSelectionBookmarkN015,parseMixedRootSelectionBookmarkN015,isMixedRootSelection} from '../domain/root-object-bookmarks.ts';
export type {EquationRefN015,MixedRootObjectRefN015,SingleEquationSelectionBookmarkN015,MixedRootSelectionBookmarkN015} from './contracts.ts';
export {validateEndnoteSelectionBookmark} from '../domain/endnote-bookmark.ts';
export type {CellEndnoteOwner,CellEndnotePosition,CellEndnoteSelectionTarget,CellEndnoteSelectionBookmark} from './contracts.ts';
export {validateCellEndnoteOwner,validateCellEndnoteSelectionBookmark} from '../domain/endnote-bookmark.ts';
export {createDocumentViewJournal,VIEW_JOURNAL_KEY} from '../application/view-journal.ts';
export type {ViewJournalEntry} from '../application/view-journal.ts';
export { createPreferencesFacade, createPreferencesFacade as createPreferencesPersistence } from '../application/persistence.ts';
export { createDocumentViewFacade, createDocumentViewFacade as createDocumentViewAdapter } from '../application/document-view.ts';
export { DOCUMENT_DEFAULTS_KEY, readDocumentDefaults, saveDocumentDefaults, resetDocumentDefaults } from '../application/document-defaults.ts';
export type { RecoverySettings } from '../domain/recovery-policy.ts';
export { DEFAULT_RECOVERY_SETTINGS, normalizeRecoverySettings, recoveryIsEnabled, recoveryDeadline } from '../domain/recovery-policy.ts';
export type { RecoveryDocumentState, RecoveryClock, RecoveryCoordinatorOptions } from '../application/recovery-coordinator.ts';
export { createRecoveryCoordinator } from '../application/recovery-coordinator.ts';
export { createSettingsBackup, parseSettingsBackup, projectEditorSettings } from '../domain/settings-backup.ts';
export type { SettingsBackup } from '../domain/settings-backup.ts';
export { captureSettingsVersion, importSettingsBackup, SETTINGS_BACKUP_KEYS } from '../application/settings-backup.ts';
export type { BackupStorage } from '../application/settings-backup.ts';
export type { Snippet, SnippetLibrary } from '../domain/snippets.ts';
export { validateSnippetLibrary } from '../domain/snippets.ts';
export { readSnippetLibrary, updateSnippetLibrary, SNIPPETS_KEY } from '../application/snippets.ts';

export type {CellTextBoxBookmark,TextBoxBookmark} from './contracts.ts';
export {validateCellTextBoxBookmark,validateTextBoxBookmark} from '../domain/textbox-bookmark.ts';
export type { EditorChromePreferences, EditorRibbonTab } from '../domain/editor-chrome.ts';
export { EDITOR_RIBBON_TABS, isEditorRibbonTab, defaultEditorChromePreferences, validateEditorChromePreferences } from '../domain/editor-chrome.ts';
export { EDITOR_CHROME_KEY, LEGACY_STYLE_PANEL_KEY, readEditorChromePreferences, createEditorChromePreferences } from '../application/editor-chrome.ts';
export type { RecentFonts } from '../domain/recent-fonts.ts';
export { RECENT_FONT_LIMIT, recentFontName, validateRecentFonts, visibleRecentFonts, prependRecentFont } from '../domain/recent-fonts.ts';
export { RECENT_FONTS_KEY, readRecentFonts, rememberRecentFont } from '../application/recent-fonts.ts';
export type { FontSetDefinition, FontSetChange } from '../domain/font-sets.ts';
export { FONT_SET_LANGUAGES, validateFontSet, validateFontSetLibrary, prepareFontSetChange } from '../domain/font-sets.ts';
export { commitFontSetChange } from '../application/font-sets.ts';
export type { PreferenceLifetimeContract, PreferenceScope, PreferenceBackup, PreferenceValidation, PreferenceVersion, NonPersistentStateContract } from '../domain/preference-lifetime.ts';
export { preferenceLifetimeContracts, nonPersistentStateContracts } from '../domain/preference-lifetime.ts';
export {
  USER_PROFILE_FORMAT_B150,
  USER_PROFILE_VERSION_B150,
  UserProfileErrorB150,
  captureUserProfileB150,
  exportUserProfileB150,
  importUserProfileB150,
  mergeUserProfilesB150,
} from '../application/user-profile-b150.ts';
export type {
  UserProfileB150,
  UserProfilePolicyB150,
  UserProfileScopeB150,
} from '../application/user-profile-b150.ts';
