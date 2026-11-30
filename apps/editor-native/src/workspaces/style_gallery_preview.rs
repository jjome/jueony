use std::{collections::HashSet, fmt, path::Path};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

use super::{
    CheckedDirectory, LinkedFileIdentity, WorkspaceMutations, WorkspaceStore, WorkspaceStoreError,
    save_owner, store::read_legacy_source,
};

#[derive(Debug)]
pub enum StyleGalleryPreviewError {
    Source(WorkspaceStoreError),
    CorruptJson,
    UnsupportedVersion,
    InvalidDefinition,
    UnsupportedDefinition,
    WorkspaceChanged,
    SourceChanged,
    InvalidExportKeymap,
    Export(std::io::Error),
}

impl fmt::Display for StyleGalleryPreviewError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Source(error) => write!(f, "{error}"),
            Self::CorruptJson => f.write_str("Invalid style gallery JSON."),
            Self::UnsupportedVersion => f.write_str("Expected a Jueony v1 style gallery and v1 style packages."),
            Self::InvalidDefinition => f.write_str("Invalid or ambiguous style gallery definition."),
            Self::UnsupportedDefinition => f.write_str("This style gallery contains shapes outside the basic preview scope."),
            Self::WorkspaceChanged => f.write_str("The expected workspace is no longer active."),
            Self::SourceChanged => f.write_str("The approved style gallery bytes changed."),
            Self::InvalidExportKeymap => f.write_str("Each shortcut must refer to one paragraph style in the profile."),
            Self::Export(error) => write!(f, "Cannot publish style gallery: {error}"),
        }
    }
}

impl std::error::Error for StyleGalleryPreviewError {}

use StyleGalleryPreviewError::*;
type Result<T> = std::result::Result<T, StyleGalleryPreviewError>;

#[derive(Debug, Serialize)]
pub struct StyleGalleryPreview {
    #[serde(skip)]
    workspace_directory: LinkedFileIdentity,
    #[serde(skip)]
    source_identity: LinkedFileIdentity,
    #[serde(skip)]
    import_entry_id: Option<String>,
    pub workspace_id: u64,
    pub workspace_revision: u64,
    pub source_sha256: String,
    pub profile_id: String,
    pub profile_name: String,
    pub organization: String,
    pub entries: Vec<GalleryEntryPreview>,
    pub declared_shortcuts: Vec<Shortcut>,
}

#[derive(Debug, Serialize)]
pub struct GalleryEntryPreview {
    pub id: String,
    pub label: String,
    pub styles: Vec<StylePreview>,
    #[serde(skip)]
    importable: bool,
}

#[derive(Debug, Serialize)]
pub struct StylePreview {
    pub package_index: usize,
    pub name: String,
    pub english_name: String,
    pub style_type: u8,
    pub next_package_index: usize,
    pub definition_sha256: String,
    #[serde(skip)]
    pub basics: StyleBasics,
}

pub struct PortableStyleImportReview {
    source_identity: LinkedFileIdentity,
    source_sha256: String,
    styles: Vec<StylePreview>,
}

impl PortableStyleImportReview {
    pub fn read(source: &Path) -> Result<Self> {
        let (file, bytes) = read_legacy_source(source).map_err(Source)?;
        let source_identity = LinkedFileIdentity::read(&file).map_err(|error| Source(error.into()))?;
        Ok(Self {
            source_identity,
            source_sha256: digest(&bytes),
            styles: read_portable_styles(&bytes)?,
        })
    }

    pub fn styles(&self) -> &[StylePreview] {
        &self.styles
    }

    pub(crate) fn hold(
        &self, source: &Path,
    ) -> Result<(std::fs::File, rhwp_wrap::PortableStylePackage)> {
        let (file, bytes) = read_legacy_source(source).map_err(|_| SourceChanged)?;
        let identity = LinkedFileIdentity::read(&file).map_err(|error| Source(error.into()))?;
        if identity != self.source_identity || digest(&bytes) != self.source_sha256 {
            return Err(SourceChanged);
        }
        let package = parse_portable_styles(&bytes, PortableStyleScope::AllSupported)?;
        styles(&package, true)?;
        Ok((file, portable_package(package)?))
    }
}

#[derive(Debug)]
pub struct StyleBasics {
    pub fonts: [String; 7],
    pub font_size: f64,
    pub bold: bool,
    pub italic: bool,
    pub alignment: String,
}

impl StyleGalleryPreview {
    pub fn select_import_entry(mut self, id: &str) -> Result<Self> {
        if !self.entries.iter().any(|entry| entry.id == id && entry.supports_style_import()) {
            return Err(UnsupportedDefinition);
        }
        self.import_entry_id = Some(id.into());
        Ok(self)
    }
}

impl GalleryEntryPreview {
    #[doc(hidden)]
    pub fn supports_style_import(&self) -> bool {
        self.importable
    }
}

impl StylePreview {
    pub fn matches_name(&self, name: &str) -> bool {
        matches!((nfc(&self.name), nfc(name)), (Ok(left), Ok(right)) if left == right)
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Shortcut {
    pub slot: u8,
    pub style_name: String,
}

impl Shortcut {
    pub fn matches_name(&self, name: &str) -> bool {
        nfc(name).is_ok_and(|name| name == self.style_name)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Profile {
    format: String,
    version: u32,
    id: String,
    name: String,
    organization: String,
    gallery: Vec<Entry>,
    shortcuts: Vec<Shortcut>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    id: String,
    label: String,
    package: Package,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Package {
    format: String,
    version: u32,
    styles: Vec<Style>,
    #[serde(default, deserialize_with = "present_value")]
    marker_styles: Option<Value>,
}

fn present_value<'de, D: serde::Deserializer<'de>>(value: D) -> std::result::Result<Option<Value>, D::Error> {
    Value::deserialize(value).map(Some)
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Style {
    name: String,
    english_name: String,
    #[serde(rename = "type")]
    style_type: u8,
    next: usize,
    #[serde(deserialize_with = "unique_shape")]
    char: Map<String, Value>,
    #[serde(deserialize_with = "unique_shape")]
    para: Map<String, Value>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PortableTabs {
    auto_left: bool,
    auto_right: bool,
    stops: Vec<PortableTabStop>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct PortableTabStop {
    position: u32,
    #[serde(rename = "type")]
    alignment: u8,
    fill: u8,
}

impl PortableTabs {
    fn is_supported(&self) -> bool {
        self.stops.len() <= 32
            && self.stops.iter().all(|stop| (1..=283465).contains(&stop.position)
                && stop.alignment <= 3 && stop.fill <= 3)
            && self.stops.windows(2).all(|pair| pair[0].position < pair[1].position)
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct PortableOutline {
    level: u8,
    definition: PortableOutlineDefinition,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct PortableOutlineDefinition {
    start: u16,
    levels: Vec<PortableOutlineLevel>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PortableOutlineLevel {
    attributes: u8,
    number_format: u8,
    width_adjust: i16,
    text_distance: i16,
    marker: (),
    format: String,
    start: u32,
}

impl PortableOutline {
    fn is_supported(&self) -> bool {
        self.level <= 6 && matches!(self.definition.levels.len(), 7 | 10)
            && self.definition.levels.iter().all(|level| {
                level.attributes <= 31 && level.attributes & 3 != 3 && level.number_format <= 14
                    && !level.format.is_empty() && level.format.chars().count() <= 500
                    && level.format.chars().all(|character| {
                        let code = u32::from(character);
                        !character.is_control() && !(0xfdd0..=0xfdef).contains(&code) && code & 0xffff < 0xfffe
                    })
            })
    }
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PortableDecoration {
    border_left: PortableBorderSide,
    border_right: PortableBorderSide,
    border_top: PortableBorderSide,
    border_bottom: PortableBorderSide,
    fill_type: String,
    fill_color: String,
    pattern_color: String,
    pattern_type: i8,
    #[serde(default, deserialize_with = "present_border_spacing", skip_serializing_if = "Option::is_none")]
    border_spacing: Option<[u16; 4]>,
}

fn present_border_spacing<'de, D: serde::Deserializer<'de>>(
    value: D,
) -> std::result::Result<Option<[u16; 4]>, D::Error> {
    <[u16; 4]>::deserialize(value).map(Some)
}

#[derive(Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct PortableBorderSide {
    #[serde(rename = "type")]
    line_type: u8,
    width: u8,
    color: String,
}

impl PortableDecoration {
    fn canonicalize(&mut self) -> bool {
        let valid_rgb = |color: &mut String| {
            color.make_ascii_lowercase();
            color.len() == 7 && color.starts_with('#') && color.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
        };
        for side in [&mut self.border_left, &mut self.border_right, &mut self.border_top, &mut self.border_bottom] {
            if side.line_type != 1 || side.width > 15 || !valid_rgb(&mut side.color) {
                return false;
            }
        }
        self.border_right == self.border_left && self.border_top == self.border_left && self.border_bottom == self.border_left
            && self.fill_type == "solid" && self.pattern_type == -1
            && self.border_spacing.is_none_or(|spacing| spacing == [0; 4])
            && valid_rgb(&mut self.fill_color) && valid_rgb(&mut self.pattern_color)
    }
}


fn unique_shape<'de, D: serde::Deserializer<'de>>(value: D) -> std::result::Result<Map<String, Value>, D::Error> {
    struct ShapeVisitor;
    impl<'de> serde::de::Visitor<'de> for ShapeVisitor {
        type Value = Map<String, Value>;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str("a shape with unique keys") }
        fn visit_map<A: serde::de::MapAccess<'de>>(self, mut input: A) -> std::result::Result<Self::Value, A::Error> {
            let mut shape = Map::new();
            while let Some(key) = input.next_key::<String>()? {
                let value = if key == "tabs" {
                    let tabs: PortableTabs = input.next_value()?;
                    if !tabs.is_supported() {
                        return Err(serde::de::Error::custom("invalid portable paragraph tabs"));
                    }
                    serde_json::to_value(tabs).map_err(serde::de::Error::custom)?
                } else if key == "decoration" {
                    let mut decoration: PortableDecoration = input.next_value()?;
                    if !decoration.canonicalize() {
                        return Err(serde::de::Error::custom("invalid portable border or fill"));
                    }
                    serde_json::to_value(decoration).map_err(serde::de::Error::custom)?
                } else if key == "outline" {
                    let outline: PortableOutline = input.next_value()?;
                    if !outline.is_supported() {
                        return Err(serde::de::Error::custom("invalid portable section outline"));
                    }
                    serde_json::to_value(outline).map_err(serde::de::Error::custom)?
                } else {
                    input.next_value()?
                };
                if shape.insert(key, value).is_some() {
                    return Err(serde::de::Error::custom("duplicate shape key"));
                }
            }
            Ok(shape)
        }
    }
    value.deserialize_map(ShapeVisitor)
}

impl WorkspaceStore {
    /// Publishes the reviewed v1 bytes while the source and workspace are pinned.
    fn with_reviewed_gallery_source<R>(
        &mut self, review: &StyleGalleryPreview, source: &Path,
        use_source: impl FnOnce(&Self, &[u8], StyleGalleryPreview) -> Result<R>,
    ) -> Result<R> {
        let workspace_directory = CheckedDirectory::open_local_for_preview(self.directory())
            .map_err(|_| Source(WorkspaceStoreError::InvalidDirectory))?;
        let workspace_identity = workspace_directory.identity()
            .map_err(|_| Source(WorkspaceStoreError::InvalidDirectory))?;
        if workspace_identity != review.workspace_directory {
            return Err(WorkspaceChanged);
        }
        let _guard = self.guard_workspace_activation(review.workspace_id, review.workspace_revision)
            .map_err(|error| match error {
                WorkspaceStoreError::StaleState => WorkspaceChanged,
                error => Source(error),
            })?;
        let parent = source.parent().ok_or(Source(WorkspaceStoreError::InvalidEntry))?;
        let _source_directory = CheckedDirectory::open_local_for_preview(parent)
            .map_err(|_| Source(WorkspaceStoreError::InvalidEntry))?;
        let (file, bytes) = read_legacy_source(source).map_err(Source)?;
        let source_identity = LinkedFileIdentity::read(&file).map_err(|error| Source(error.into()))?;
        if source_identity != review.source_identity || digest(&bytes) != review.source_sha256 {
            return Err(SourceChanged);
        }
        let parsed = parse(&bytes, review.workspace_id, review.workspace_revision, workspace_identity, source_identity)?;
        use_source(self, &bytes, parsed)
    }

    pub(crate) fn with_reviewed_gallery_styles<R>(
        &mut self, review: &StyleGalleryPreview, source: &Path,
        import: impl FnOnce(&rhwp_wrap::PortableStylePackage) -> R,
    ) -> Result<R> {
        self.with_reviewed_gallery_source(review, source, |_, bytes, parsed| {
            let entry = match review.import_entry_id.as_deref() {
                Some(id) => parsed.entries.iter().find(|entry| entry.id == id).ok_or(SourceChanged)?,
                None => {
                    let [entry] = parsed.entries.as_slice() else { return Err(UnsupportedDefinition) };
                    entry
                }
            };
            if !entry.supports_style_import() {
                return Err(UnsupportedDefinition);
            }
            let profile = read_gallery_profile(bytes)?;
            let entry = profile.gallery.into_iter().find(|candidate| candidate.id == entry.id)
                .ok_or(InvalidDefinition)?;
            styles(&entry.package, true)?;
            Ok(import(&portable_package(entry.package)?))
        })
    }

    pub fn export_reviewed_style_gallery(
        &mut self, review: &StyleGalleryPreview, source: &Path, destination: &Path,
    ) -> Result<()> {
        self.with_reviewed_gallery_source(review, source, |store, bytes, parsed| {
            for shortcut in &parsed.declared_shortcuts {
                let mut styles = parsed.entries.iter().flat_map(|entry| &entry.styles)
                    .filter(|style| shortcut.matches_name(&style.name));
                if !styles.next().is_some_and(|style| style.style_type == 0) || styles.next().is_some() {
                    return Err(InvalidExportKeymap);
                }
            }
            if !destination.is_absolute()
                || !destination.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
            {
                return Err(Source(WorkspaceStoreError::InvalidEntry));
            }
            let filename = destination.file_name().filter(|name| !name.as_encoded_bytes().contains(&b':'))
                .ok_or(Source(WorkspaceStoreError::InvalidEntry))?;
            let parent = destination.parent().ok_or(Source(WorkspaceStoreError::InvalidEntry))?;
            let destination_directory = CheckedDirectory::open_local_for_preview(parent)
                .map_err(|_| Source(WorkspaceStoreError::InvalidEntry))?;
            let target = destination_directory.canonical_path()
                .map_err(|_| Source(WorkspaceStoreError::InvalidEntry))?.join(filename);
            let roots = store.state().workspaces().iter()
                .filter_map(|workspace| Some((workspace.id(), workspace.work_root()?)));
            if let Some((owner, root, relative)) = save_owner(&target, roots).map_err(Export)? {
                let policy = WorkspaceMutations::for_workspace(root, store.directory(), owner).map_err(Export)?;
                let prepared = policy.prepare_copy(relative).map_err(Export)?;
                policy.publish_copy(prepared, bytes).map_err(Export)
            } else {
                crate::native_storage::write_new_output(&target, bytes).map_err(Export)
            }
        })
    }

    pub fn preview_style_gallery_in(directory: &Path, expected_workspace: u64, source: &Path) -> Result<StyleGalleryPreview> {
        let _directory = CheckedDirectory::open_local_for_preview(directory)
            .map_err(|_| Source(WorkspaceStoreError::InvalidDirectory))?;
        Self::open(directory).map_err(Source)?.preview_style_gallery(expected_workspace, source)
    }

    /// Reads a portable profile within an explicitly selected workspace. No
    /// document, view preferences, or shortcut store is opened.
    pub fn preview_style_gallery(&mut self, expected_workspace: u64, source: &Path) -> Result<StyleGalleryPreview> {
        let workspace_directory = CheckedDirectory::open_local_for_preview(self.directory())
            .map_err(|_| Source(WorkspaceStoreError::InvalidDirectory))?;
        self.refresh().map_err(Source)?;
        let revision = self.state().revision();
        if self.state().active_workspace().map(|id| id.get()) != Some(expected_workspace) {
            return Err(WorkspaceChanged);
        }
        let parent = source.parent().ok_or(Source(WorkspaceStoreError::InvalidEntry))?;
        let _source_directory = CheckedDirectory::open_local_for_preview(parent)
            .map_err(|_| Source(WorkspaceStoreError::InvalidEntry))?;
        let (file, bytes) = read_legacy_source(source).map_err(Source)?;
        let workspace_identity = workspace_directory.identity()
            .map_err(|_| Source(WorkspaceStoreError::InvalidDirectory))?;
        let source_identity = LinkedFileIdentity::read(&file).map_err(|error| Source(error.into()))?;
        let preview = parse(&bytes, expected_workspace, revision, workspace_identity, source_identity)?;
        self.refresh().map_err(Source)?;
        if self.state().revision() != revision || self.state().active_workspace().map(|id| id.get()) != Some(expected_workspace) {
            return Err(WorkspaceChanged);
        }
        Ok(preview)
    }
}

/// One paragraph style definition apart from its local name: the shapes, the English
/// name and the name of its next style. It is canonicalized the same way for a profile
/// entry and for a definition exported from a stored document.
#[derive(Debug, PartialEq)]
pub(crate) struct PortableShapes {
    paragraph: Value,
    character: Value,
    english_name: String,
    /// The next style's NFC name inside the same package; a self link names the style itself.
    next_name: String,
}

/// What a number declaration of a reviewed profile names inside that profile.
#[derive(Debug, PartialEq)]
pub(crate) enum GalleryShortcutDefinition {
    /// Exactly one importable paragraph style of the profile carries the name.
    Paragraph(PortableShapes),
    Missing,
    Ambiguous,
    CharacterStyle,
    Unsupported,
}

#[derive(Debug, PartialEq)]
pub(crate) struct GalleryShortcutDeclaration {
    pub(crate) slot: u8,
    pub(crate) style_name: String,
    pub(crate) definition: GalleryShortcutDefinition,
}

impl GalleryShortcutDeclaration {
    pub(crate) fn matches_name(&self, name: &str) -> bool {
        nfc(name).is_ok_and(|name| name == self.style_name)
    }
}

fn canonical_shapes(package: &Package, index: usize) -> Result<PortableShapes> {
    let style = package.styles.get(index).ok_or(InvalidDefinition)?;
    let next = package.styles.get(style.next).ok_or(InvalidDefinition)?;
    let definition = portable_paragraph_definition(Style {
        name: style.name.clone(), english_name: style.english_name.clone(), style_type: style.style_type,
        next: style.next, char: style.char.clone(), para: style.para.clone(),
    });
    Ok(PortableShapes {
        paragraph: definition.paragraph, character: definition.character,
        english_name: nfc(&style.english_name)?, next_name: nfc(&next.name)?,
    })
}

/// The definition of the first style in an engine-exported portable paragraph package.
pub(crate) fn stored_portable_shapes(exported: &[u8]) -> Result<PortableShapes> {
    let package = parse_portable_styles(exported, PortableStyleScope::Paragraphs)?;
    styles(&package, true)?;
    canonical_shapes(&package, 0)
}

fn declared_shortcut_definitions(profile: Profile) -> Result<Vec<GalleryShortcutDeclaration>> {
    let definitions: Vec<(&Package, usize)> = profile.gallery.iter()
        .flat_map(|entry| (0..entry.package.styles.len()).map(move |index| (&entry.package, index)))
        .collect();
    let mut declarations = Vec::with_capacity(profile.shortcuts.len());
    for shortcut in &profile.shortcuts {
        let style_name = nfc(&shortcut.style_name)?;
        let mut named = Vec::new();
        for &(package, index) in &definitions {
            if nfc(&package.styles[index].name)? == style_name {
                named.push((package, index));
            }
        }
        let definition = match named.as_slice() {
            [] => GalleryShortcutDefinition::Missing,
            [(package, index)] => {
                let style = &package.styles[*index];
                if style.style_type != 0 {
                    GalleryShortcutDefinition::CharacterStyle
                } else if validate_shapes(&style.char, &style.para, true).is_err() {
                    GalleryShortcutDefinition::Unsupported
                } else {
                    match canonical_shapes(package, *index) {
                        Ok(shapes) => GalleryShortcutDefinition::Paragraph(shapes),
                        Err(_) => GalleryShortcutDefinition::Unsupported,
                    }
                }
            }
            _ => GalleryShortcutDefinition::Ambiguous,
        };
        declarations.push(GalleryShortcutDeclaration { slot: shortcut.slot, style_name, definition });
    }
    declarations.sort_by_key(|declaration| declaration.slot);
    Ok(declarations)
}

impl WorkspaceStore {
    /// Reads the number declarations of the reviewed bytes while the source and
    /// workspace are pinned. A replaced or edited profile is `SourceChanged`.
    pub(crate) fn with_reviewed_gallery_shortcuts<R>(
        &mut self, review: &StyleGalleryPreview, source: &Path,
        use_declarations: impl FnOnce(&[GalleryShortcutDeclaration]) -> R,
    ) -> Result<R> {
        self.with_reviewed_gallery_source(review, source, |_, bytes, _| {
            let declarations = declared_shortcut_definitions(read_gallery_profile(bytes)?)?;
            Ok(use_declarations(&declarations))
        })
    }
}

fn read_gallery_profile(bytes: &[u8]) -> Result<Profile> {
    let source = std::str::from_utf8(bytes).map_err(|_| CorruptJson)?;
    if source.encode_utf16().count() > 2_000_000 {
        return Err(Source(WorkspaceStoreError::TooLarge));
    }
    serde_json::from_str(source.strip_prefix('\u{feff}').unwrap_or(source)).map_err(|error| {
        if error.is_syntax() || error.is_eof() { CorruptJson } else { InvalidDefinition }
    })
}

fn parse(
    bytes: &[u8], workspace_id: u64, workspace_revision: u64,
    workspace_directory: LinkedFileIdentity, source_identity: LinkedFileIdentity,
) -> Result<StyleGalleryPreview> {
    let mut profile = read_gallery_profile(bytes)?;
    if profile.format != "jueony-style-gallery-profile" || profile.version != 1 {
        return Err(UnsupportedVersion);
    }
    if !identifier(&profile.id) || !valid_text(&profile.name, 120, false)
        || !valid_text(&profile.organization, 120, false) || profile.gallery.len() > 32
        || profile.shortcuts.len() > 10 || profile.gallery.is_empty() && profile.shortcuts.is_empty()
    {
        return Err(InvalidDefinition);
    }
    let mut entry_ids = HashSet::new();
    let mut labels = HashSet::new();
    let mut entries = Vec::new();
    for entry in profile.gallery {
        if !identifier(&entry.id) || !valid_text(&entry.label, 120, false)
            || !entry_ids.insert(entry.id.clone())
        {
            return Err(InvalidDefinition);
        }
        let label = nfc(&entry.label)?;
        if !labels.insert(label.to_lowercase()) {
            return Err(InvalidDefinition);
        }
        let checked = styles(&entry.package, false)?;
        let definitions = &entry.package.styles;
        let importable = (definitions.iter().all(|style| style.style_type == 0)
            || portable_character_entry(definitions))
            && definitions.iter().all(|style| validate_shapes(&style.char, &style.para, true).is_ok());
        entries.push(GalleryEntryPreview { id: entry.id, label, styles: checked, importable });
    }
    let mut slots = HashSet::new();
    for shortcut in &mut profile.shortcuts {
        if shortcut.slot > 9 || !slots.insert(shortcut.slot) || !valid_text(&shortcut.style_name, 250, false) {
            return Err(InvalidDefinition);
        }
        shortcut.style_name = nfc(&shortcut.style_name)?;
    }
    profile.shortcuts.sort_by_key(|value| value.slot);
    Ok(StyleGalleryPreview {
        workspace_directory, source_identity,
        import_entry_id: None,
        workspace_id, workspace_revision, source_sha256: digest(bytes), profile_id: profile.id,
        profile_name: nfc(&profile.name)?, organization: nfc(&profile.organization)?, entries,
        declared_shortcuts: profile.shortcuts,
    })
}

/// Validates a standalone plain two-style v1 package with a closed mutual next-style link.
pub fn read_portable_paragraph_pair(bytes: &[u8]) -> Result<Vec<StylePreview>> {
    let package = parse_portable_styles(bytes, PortableStyleScope::Pair)?;
    styles(&package, true)
}

/// Validates a standalone v1 package whose next-style links stay inside the package.
pub fn read_portable_paragraph_styles(bytes: &[u8]) -> Result<Vec<StylePreview>> {
    let package = parse_portable_styles(bytes, PortableStyleScope::Paragraphs)?;
    styles(&package, true)
}

/// Validates a standalone package of paragraph styles or one character style.
pub fn read_portable_styles(bytes: &[u8]) -> Result<Vec<StylePreview>> {
    let package = parse_portable_styles(bytes, PortableStyleScope::AllSupported)?;
    styles(&package, true)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum PortableStyleScope { Pair, Paragraphs, AllSupported }

pub(crate) fn hold_portable_styles(
    source: &Path, scope: PortableStyleScope,
) -> Result<(std::fs::File, rhwp_wrap::PortableStylePackage)> {
    let (hold, bytes) = read_legacy_source(source).map_err(Source)?;
    let package = parse_portable_styles(&bytes, scope)?;
    styles(&package, true)?;
    Ok((hold, portable_package(package)?))
}

fn portable_package(package: Package) -> Result<rhwp_wrap::PortableStylePackage> {
    if matches!(package.styles.as_slice(), [style] if style.style_type == 1) {
        if !portable_character_entry(&package.styles) {
            return Err(UnsupportedDefinition);
        }
        let style = package.styles.into_iter().next().ok_or(InvalidDefinition)?;
        return Ok(rhwp_wrap::PortableStylePackage::Character(portable_paragraph_definition(style)));
    }
    Ok(rhwp_wrap::PortableStylePackage::Paragraphs(
        package.styles.into_iter().map(|style| rhwp_wrap::PortableParagraphStyleEntry {
            next_package_index: style.next,
            definition: portable_paragraph_definition(style),
        }).collect(),
    ))
}

fn portable_character_entry(styles: &[Style]) -> bool {
    matches!(styles, [style] if style.style_type == 1 && style.next == 0
        && !["tabs", "decoration", "outline"].iter().any(|key| style.para.contains_key(*key)))
}

fn portable_paragraph_definition(mut style: Style) -> rhwp_wrap::PortableParagraphStyleDefinition {
    for key in ["borderConnect", "borderIgnoreMargin"] {
        style.para.entry(key.to_owned()).or_insert(Value::Bool(false));
    }
    for key in ["underlineColor", "strikeColor", "textColor", "shadeColor", "shadowColor"] {
        if let Some(Value::String(color)) = style.char.get_mut(key) {
            color.make_ascii_lowercase();
        }
    }
    fn canonicalize_numbers(value: &mut Value) {
        match value {
            Value::Number(number) => {
                if let Some(integer) = number.as_f64().filter(|number| number.fract() == 0.0) {
                    *number = (integer as i64).into();
                }
            }
            Value::Array(values) => values.iter_mut().for_each(canonicalize_numbers),
            Value::Object(values) => values.values_mut().for_each(canonicalize_numbers),
            _ => {}
        }
    }
    if style.para.get("tabs").is_some_and(|tabs| tabs["autoLeft"] == false && tabs["autoRight"] == false
        && tabs["stops"].as_array().is_some_and(Vec::is_empty))
    {
        style.para.remove("tabs");
    }
    let mut paragraph = Value::Object(style.para);
    let mut character = Value::Object(style.char);
    canonicalize_numbers(&mut paragraph);
    canonicalize_numbers(&mut character);
    rhwp_wrap::PortableParagraphStyleDefinition {
        name: style.name, english_name: style.english_name, paragraph, character,
    }
}

fn parse_portable_styles(bytes: &[u8], scope: PortableStyleScope) -> Result<Package> {
    if bytes.len() > 256_000 {
        return Err(Source(WorkspaceStoreError::TooLarge));
    }
    let package: Package = serde_json::from_slice(bytes).map_err(|error| {
        if error.is_syntax() || error.is_eof() { CorruptJson } else { InvalidDefinition }
    })?;
    if scope == PortableStyleScope::AllSupported && portable_character_entry(&package.styles) {
        return Ok(package);
    }
    if package.styles.iter().any(|style| style.style_type != 0) {
        return Err(UnsupportedDefinition);
    }
    if scope == PortableStyleScope::Pair && !matches!(package.styles.as_slice(), [first, second] if first.next == 1 && second.next == 0) {
        return Err(UnsupportedDefinition);
    }
    Ok(package)
}

fn styles(package: &Package, portable_references: bool) -> Result<Vec<StylePreview>> {
    if package.format != "jueony-styles" || package.version != 1 {
        return Err(UnsupportedVersion);
    }
    if !(1..=64).contains(&package.styles.len()) {
        return Err(InvalidDefinition);
    }
    if package.marker_styles.is_some() {
        return Err(UnsupportedDefinition);
    }
    let mut local_names = HashSet::new();
    let mut english_names = HashSet::new();
    let mut preview = Vec::new();
    for (index, style) in package.styles.iter().enumerate() {
        let target = package.styles.get(style.next).ok_or(InvalidDefinition)?;
        if style.style_type > 1 || style.style_type == 0 && target.style_type != 0
            || !valid_text(&style.name, 250, false) || !valid_text(&style.english_name, 250, true)
            || !local_names.insert(nfc(&style.name)?)
            || !style.english_name.is_empty() && !english_names.insert(nfc(&style.english_name)?)
        {
            return Err(InvalidDefinition);
        }
        validate_shapes(&style.char, &style.para, portable_references)?;
        let definition = serde_json::to_vec(style).map_err(|_| InvalidDefinition)?;
        let basics = StyleBasics {
            fonts: serde_json::from_value(style.char["fontFamilies"].clone()).map_err(|_| InvalidDefinition)?,
            font_size: style.char["fontSize"].as_f64().ok_or(InvalidDefinition)?,
            bold: style.char["bold"].as_bool().ok_or(InvalidDefinition)?,
            italic: style.char["italic"].as_bool().ok_or(InvalidDefinition)?,
            alignment: style.para["alignment"].as_str().ok_or(InvalidDefinition)?.into(),
        };
        preview.push(StylePreview {
            package_index: index, name: style.name.clone(), english_name: style.english_name.clone(),
            style_type: style.style_type, next_package_index: style.next, definition_sha256: digest(&definition),
            basics,
        });
    }
    Ok(preview)
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn identifier(value: &str) -> bool {
    let ascii_alnum = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit();
    value.len() <= 80 && value.as_bytes().first().copied().is_some_and(ascii_alnum)
        && value.bytes().all(|b| ascii_alnum(b) || b"._-".contains(&b))
}

fn valid_text(value: &str, limit: usize, empty_allowed: bool) -> bool {
    (empty_allowed || !value.trim().is_empty()) && value.encode_utf16().count() <= limit
        && !value.bytes().any(|b| b < 32 || b == 127)
}

fn validate_shapes(char: &Map<String, Value>, para: &Map<String, Value>, portable_references: bool) -> Result<()> {
    const COLORS: &[&str] = &["underlineColor", "strikeColor", "textColor", "shadeColor", "shadowColor"];
    const CHAR_FLAGS: &[&str] = &["bold", "italic", "underline", "strikethrough", "subscript", "superscript", "emboss", "engrave", "kerning"];
    const PARA_FLAGS: &[&str] = &["widowOrphan", "keepWithNext", "keepLines", "pageBreakBefore", "fontLineHeight", "singleLine", "autoSpaceKrEn", "autoSpaceKrNum"];
    const CHAR_NUMBERS: &[(&str, i32, i32, bool)] = &[
        ("fontSize", 100, 20000, false),
        ("shadowType", 0, 2, true), ("outlineType", 0, 6, true), ("emphasisDot", 0, 15, true),
        ("underlineShape", 0, 16, true), ("strikeShape", 0, 16, true),
        ("shadowOffsetX", -128, 127, false), ("shadowOffsetY", -128, 127, false),
    ];
    const PARA_NUMBERS: &[(&str, i32, i32, bool)] = &[
        ("lineSpacing", 0, 1000, false), ("marginLeft", -1000, 1000, false),
        ("marginRight", -1000, 1000, false), ("indent", -1000, 1000, false),
        ("spacingBefore", 0, 1000, false), ("spacingAfter", 0, 1000, false),
        ("verticalAlign", 0, 3, true), ("englishBreakUnit", 0, 3, true), ("koreanBreakUnit", 0, 3, true),
    ];
    const LANGUAGE_VALUES: &[(&str, i32, i32)] = &[("ratios", 1, 255), ("relativeSizes", 1, 255),
        ("spacings", -128, 127), ("charOffsets", -128, 127)];
    const OPTIONAL_PARA: &[&str] = &["borderConnect", "borderIgnoreMargin"];
    let char_known = |key: &str| matches!(key, "fontFamilies" | "underlineType")
        || portable_references && key == "decoration"
        || COLORS.contains(&key) || CHAR_FLAGS.contains(&key)
        || CHAR_NUMBERS.iter().any(|item| item.0 == key) || LANGUAGE_VALUES.iter().any(|item| item.0 == key);
    let para_known = |key: &str| matches!(key, "alignment" | "lineSpacingType")
        || portable_references && matches!(key, "tabs" | "decoration" | "outline")
        || PARA_FLAGS.contains(&key) || OPTIONAL_PARA.contains(&key) || PARA_NUMBERS.iter().any(|item| item.0 == key);
    if char.keys().any(|key| !char_known(key)) || para.keys().any(|key| !para_known(key)) {
        return Err(UnsupportedDefinition);
    }
    if char.get("decoration").is_some_and(|decoration| decoration.get("borderSpacing").is_some())
        || para.get("decoration").is_some_and(|decoration| decoration.get("borderSpacing").is_none())
    {
        return Err(InvalidDefinition);
    }
    let number = |value: &Value, min: i32, max: i32, integer: bool| value.as_f64().is_some_and(|number|
        (f64::from(min)..=f64::from(max)).contains(&number) && (!integer || number.fract() == 0.0));
    let numbers = |shape: &Map<String, Value>, ranges: &[(&str, i32, i32, bool)]| ranges.iter()
        .all(|&(key, min, max, integer)| shape.get(key).is_some_and(|value| number(value, min, max, integer)));
    let flags = |shape: &Map<String, Value>, keys: &[&str]| keys.iter().all(|key| shape.get(*key).is_some_and(Value::is_boolean));
    let seven = |key: &str| char.get(key).and_then(Value::as_array).filter(|values| values.len() == 7);
    if !numbers(char, CHAR_NUMBERS) || !numbers(para, PARA_NUMBERS)
        || !flags(char, CHAR_FLAGS) || !flags(para, PARA_FLAGS)
        || OPTIONAL_PARA.iter().any(|key| para.get(*key).is_some_and(|value| !value.is_boolean()))
        || !COLORS.iter().all(|key| char.get(*key).and_then(Value::as_str).is_some_and(|color|
            color.len() == 7 && color.starts_with('#') && color.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)))
        || !seven("fontFamilies").is_some_and(|values| values.iter().all(|value|
            value.as_str().is_some_and(|name| valid_text(name, 250, false))))
        || !LANGUAGE_VALUES.iter().all(|&(key, min, max)| seven(key)
            .is_some_and(|values| values.iter().all(|value| number(value, min, max, true))))
        || !matches!(char.get("underlineType").and_then(Value::as_str), Some("None" | "Bottom" | "Top"))
        || !matches!(para.get("alignment").and_then(Value::as_str), Some("justify" | "left" | "right" | "center" | "distribute" | "distribute-space"))
        || !matches!(para.get("lineSpacingType").and_then(Value::as_str), Some("Percent" | "Fixed" | "SpaceOnly" | "Minimum"))
    {
        return Err(InvalidDefinition);
    }
    Ok(())
}

fn nfc(value: &str) -> Result<String> {
    if value.is_empty() { return Ok(String::new()); }
    #[link(name = "normaliz")]
    unsafe extern "system" {
        fn NormalizeString(form: i32, src: *const u16, src_len: i32, dst: *mut u16, dst_len: i32) -> i32;
    }
    const NFC: i32 = 1;
    let source: Vec<_> = value.encode_utf16().collect();
    let length = i32::try_from(source.len()).map_err(|_| InvalidDefinition)?;
    // A null output asks Windows for the required capacity for this input.
    let capacity = unsafe { NormalizeString(NFC, source.as_ptr(), length, std::ptr::null_mut(), 0) };
    if capacity <= 0 { return Err(InvalidDefinition); }
    let mut output = vec![0; capacity as usize];
    let written = unsafe { NormalizeString(NFC, source.as_ptr(), length, output.as_mut_ptr(), capacity) };
    if written <= 0 { return Err(InvalidDefinition); }
    String::from_utf16(&output[..written as usize]).map_err(|_| InvalidDefinition)
}
