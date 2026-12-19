//! 파일 › XML 문서: 서식 만들기, 서식마당, 열기, 저장하기, 유효성 검사, and the 필드 and 필드 그룹
//! commands. Every change of the document is one undo step; the caret's field names the one a
//! command works on.

use super::*;

use jueony_editor_native::document_reading::{XmlFormEdit, XmlFormField};
use windows::Win32::UI::WindowsAndMessaging::{
    IDNO, IDYES, MB_ICONQUESTION, MB_ICONWARNING, MB_YESNO, MB_YESNOCANCEL, MESSAGEBOX_RESULT, MESSAGEBOX_STYLE,
};

use crate::file_dialog::exchange_files::{ExchangeFile, open_xml, save_exchange_file};
use crate::reading_dialogs::{self as dialogs, Choice};
use crate::xml_form::{self, XmlForm};
use crate::xml_schema::{self, Node, Path as NodePath, Schema};

const NO_FORM: &str = "이 문서에는 XML 서식이 없습니다. 파일 › XML 문서 › XML 서식 만들기로 먼저 만드세요.";
const NO_FIELD: &str = "XML 필드에 캐럿을 두고 실행하세요.";
const READ_ONLY: &str = "읽기 전용 문서의 XML 서식은 바꿀 수 없습니다.";

pub(super) fn ask(hwnd: HWND, title: &str, text: &str, style: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
    let text: Vec<u16> = text.encode_utf16().chain([0]).collect();
    let title: Vec<u16> = title.encode_utf16().chain([0]).collect();
    unsafe { windows::Win32::UI::WindowsAndMessaging::MessageBoxW(Some(hwnd), PCWSTR(text.as_ptr()), PCWSTR(title.as_ptr()), style) }
}

/// A row of the element tree: the name under its parents, what it is, and how many fields it has.
fn tree_row(schema: &Schema, path: &NodePath, node: &Node, fields: &[XmlFormField]) -> String {
    let bound = if node.value.is_some() {
        match fields.iter().filter(|field| schema.resolve(&field.name).as_ref() == Some(path)).count() {
            0 => String::new(),
            count => format!(" - 필드 {count}개"),
        }
    } else {
        String::new()
    };
    let label = if node.label.is_empty() { String::new() } else { format!(" {}", node.label) };
    format!("{}{}{label} ({}){bound}", "    ".repeat(path.len()), node.name, node.kind_text())
}

/// The groups a field can go into, with the rows that name them.
fn group_rows(schema: &Schema, with_values: bool) -> (Vec<NodePath>, Vec<String>) {
    schema.nodes().into_iter().filter(|(path, node)| node.is_group() || path.is_empty() || (with_values && !node.name.starts_with('@')))
        .map(|(path, node)| {
            let row = format!("{}{}", "    ".repeat(path.len()), node.name);
            (path, row)
        }).unzip()
}

impl WindowState {
    /// Runs a dialog with the window's own shortcuts off and gives the focus back.
    pub(super) fn with_dialog<T>(&self, hwnd: HWND, show: impl FnOnce() -> T) -> T {
        self.file_prompt.set(true);
        let result = show();
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        result
    }

    pub(super) fn reading_command_ready(&self, hwnd: HWND) -> bool {
        !self.file_prompt.get() && !self.tsf_is_composing() && self.drain_tsf(hwnd, false)
    }

    /// The document's form, if it may be changed; otherwise says why not.
    fn editable_form(&self, hwnd: HWND) -> Option<XmlForm> {
        if !self.reading_command_ready(hwnd) {
            return None;
        }
        if self.preview.borrow().content_read_only() {
            self.set_notice(hwnd, READ_ONLY);
            return None;
        }
        let form = self.preview.borrow().xml_form();
        if form.is_none() {
            self.set_notice(hwnd, NO_FORM);
        }
        form
    }

    /// Applies `edits` as one undo step and tells `done`, or that it could not.
    fn apply_xml_edits(&self, hwnd: HWND, edits: &[XmlFormEdit], done: &str) -> bool {
        let result = self.preview.borrow_mut().edit_xml_form(edits);
        match result {
            Ok(_) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
                self.set_notice(hwnd, done);
                true
            }
            Err(_) => {
                self.set_notice(hwnd, "이 자리나 이 문서에서는 XML 필드를 바꿀 수 없습니다. 병합된 칸에 걸친 반복 행인지 확인하세요.");
                false
            }
        }
    }

    /// Changes the form's tree: the new schema, the renames that keep the fields bound, then
    /// `more`.
    fn apply_schema(
        &self, hwnd: HWND, form: &XmlForm, schema: Schema, moved: impl Fn(&NodePath) -> Option<NodePath>, more: Vec<XmlFormEdit>, done: &str,
    ) -> bool {
        let changed = XmlForm { name: form.name.clone(), schema };
        let fields = self.preview.borrow().xml_form_fields();
        let mut edits = vec![changed.template()];
        edits.extend(changed.renames(&form.schema, &fields, moved));
        edits.extend(more);
        self.apply_xml_edits(hwnd, &edits, done)
    }

    fn read_xml_file(&self, hwnd: HWND, title: &str, schema: bool) -> Option<(PathBuf, String)> {
        let path = match self.with_dialog(hwnd, || open_xml(hwnd, title, schema)) {
            Ok(path) => path?,
            Err(error) => {
                show_file_error(hwnd, &error.to_string());
                return None;
            }
        };
        let small = std::fs::metadata(&path).is_ok_and(|data| data.len() <= xml_schema::MOST_BYTES as u64);
        let text = if small { std::fs::read(&path).map_err(|_| "XML 파일을 읽을 수 없습니다.".to_owned()) } else { Err("XML 파일이 너무 큽니다.".to_owned()) }
            .and_then(|bytes| xml_schema::decode(&bytes));
        match text {
            Ok(text) => Some((path, text)),
            Err(error) => {
                show_file_error(hwnd, &error);
                None
            }
        }
    }

    /// XML 서식 만들기: the element tree of a chosen XSD or sample XML (or of the document's own
    /// form), whose elements go into the document as fields one by one or as a whole form.
    pub(super) fn create_xml_form(&self, hwnd: HWND) {
        if !self.reading_command_ready(hwnd) {
            return;
        }
        if self.preview.borrow().content_read_only() {
            return self.set_notice(hwnd, READ_ONLY);
        }
        let present = self.preview.borrow().xml_form();
        let (form, fresh) = match present {
            Some(form) => {
                let answer = ask(hwnd, "XML 서식 만들기", &format!(
                    "이 문서에는 이미 '{}' 서식이 있습니다. 그 서식에 필드를 더 넣을까요?\n\n'아니요'를 누르면 다른 스키마나 XML 문서로 서식을 바꿉니다.", form.name,
                ), MB_YESNOCANCEL | MB_ICONQUESTION);
                match answer {
                    IDYES => (form, false),
                    IDNO => match self.load_schema(hwnd) {
                        Some(form) => (form, true),
                        None => return,
                    },
                    _ => return,
                }
            }
            None => match self.load_schema(hwnd) {
                Some(form) => (form, true),
                None => return,
            },
        };
        let fields = self.preview.borrow().xml_form_fields();
        let nodes: Vec<(NodePath, Node)> = form.schema.nodes().into_iter().map(|(path, node)| (path, node.clone())).collect();
        let rows = nodes.iter().map(|(path, node)| tree_row(&form.schema, path, node, &fields)).collect();
        let mut note = "'필드 넣기'는 고른 요소를 캐럿 자리에, '서식 전체 넣기'는 캐럿이 있는 문단 다음에 모든 요소를 넣습니다. 여러 번 나오는 그룹은 표가 됩니다.".to_owned();
        for left_out in form.schema.notes.iter().take(2) {
            note.push('\n');
            note.push_str(left_out);
        }
        let chosen = self.with_dialog(hwnd, || dialogs::choose(hwnd, Choice {
            title: "XML 서식 만들기", label: "XML 요소(&E):", rows, actions: &["필드 넣기(&I)", "서식 전체 넣기(&A)", "서식만 저장(&S)"], several: true,
            note: &note,
        }));
        let Some((action, rows)) = chosen else { return };
        let mut edits = if fresh { vec![form.template()] } else { Vec::new() };
        let mut key = xml_form::free_key(&fields);
        let done = match action {
            0 => {
                let mut count = 0;
                // An empty field put in at the caret goes after the empty ones already there.
                for (path, node) in rows.iter().filter_map(|row| nodes.get(*row)) {
                    if node.value.is_none() {
                        continue;
                    }
                    key += 1;
                    let edit = form.spec(path, key).and_then(|spec| self.preview.borrow().xml_field_at_caret(spec));
                    let Some(edit) = edit else {
                        return self.set_notice(hwnd, "필드는 본문이나 표 칸의 캐럿 자리에 넣습니다. 블록을 풀고 캐럿을 두세요.");
                    };
                    edits.push(edit);
                    count += 1;
                }
                if count == 0 {
                    return self.set_notice(hwnd, "값이 들어가는 요소를 고르세요. 그룹에는 필드를 넣을 수 없습니다.");
                }
                format!("XML 필드 {count}개를 넣었습니다.")
            }
            1 => {
                let after = self.preview.borrow().caret_body_paragraph();
                edits.push(XmlFormEdit::Append { after, parts: xml_form::form_parts(&form, key) });
                format!("'{}' XML 서식을 만들었습니다.", form.name)
            }
            _ => format!("'{}' XML 서식을 문서에 담았습니다. 필드는 나중에 넣을 수 있습니다.", form.name),
        };
        self.apply_xml_edits(hwnd, &edits, &done);
    }

    /// The form a chosen XSD or sample XML describes.
    fn load_schema(&self, hwnd: HWND) -> Option<XmlForm> {
        let (path, text) = self.read_xml_file(hwnd, "XML 스키마나 예제 XML 문서 고르기", true)?;
        let schema = if xml_schema::is_schema(&text) { Schema::from_xsd(&text) } else { Schema::from_sample(&text) };
        match schema {
            Ok(schema) => {
                let name = path.file_stem().and_then(|name| name.to_str()).unwrap_or(&schema.root.name).to_owned();
                Some(XmlForm { name, schema })
            }
            Err(error) => {
                show_file_error(hwnd, &error);
                None
            }
        }
    }

    /// XML 서식마당: the user's saved forms.
    pub(super) fn open_xml_forms(&self, hwnd: HWND) {
        if !self.reading_command_ready(hwnd) {
            return;
        }
        loop {
            let saved = crate::xml_form_store::list();
            let rows = saved.iter().map(|form| form.name.clone()).collect();
            let chosen = self.with_dialog(hwnd, || dialogs::choose(hwnd, Choice {
                title: "XML 서식마당", label: "저장한 XML 서식(&F):", rows, actions: &["열기(&O)", "현재 문서 등록(&R)", "삭제(&E)"], several: false,
                note: "열기는 고른 서식으로 새 문서를 만듭니다. 현재 문서 등록은 이 문서의 XML 서식을 이름을 붙여 저장합니다.",
            }));
            let Some((action, rows)) = chosen else { return };
            let form = rows.first().and_then(|row| saved.get(*row));
            match (action, form) {
                (0, Some(form)) => {
                    self.open_saved_xml_form(hwnd, form);
                    return;
                }
                (1, _) => {
                    self.register_xml_form(hwnd);
                    return;
                }
                (2, Some(form)) => {
                    let answer = ask(hwnd, "XML 서식마당", &format!("'{}' 서식을 지울까요? 지운 서식은 되돌릴 수 없습니다.", form.name), MB_YESNO | MB_ICONWARNING);
                    if answer == IDYES && crate::xml_form_store::delete(form).is_err() {
                        return show_file_error(hwnd, "서식을 지울 수 없습니다.");
                    }
                }
                _ => return self.set_notice(hwnd, "저장한 XML 서식이 없습니다. XML 서식이 있는 문서에서 '현재 문서 등록'으로 저장하세요."),
            }
        }
    }

    /// Opens a saved form as a new document; true when it opened.
    fn open_saved_xml_form(&self, hwnd: HWND, form: &crate::xml_form_store::SavedForm) -> bool {
        match crate::xml_form_store::read(form) {
            Ok(bytes) => {
                let opened = self.open_merged_document(hwnd, &bytes);
                if opened {
                    self.set_notice(hwnd, &format!("'{}' 서식으로 새 문서를 만들었습니다.", form.name));
                }
                opened
            }
            Err(_) => {
                show_file_error(hwnd, "저장한 서식을 읽을 수 없습니다.");
                false
            }
        }
    }

    fn register_xml_form(&self, hwnd: HWND) {
        let Some(form) = self.preview.borrow().xml_form() else { return self.set_notice(hwnd, NO_FORM) };
        let Some((name, empty)) = self.with_dialog(hwnd, || {
            dialogs::name(hwnd, "XML 서식 등록", "서식 이름(&N):", &form.name, Some(("지금 들어 있는 값은 비우고 저장(&E)", true)))
        }) else { return };
        if crate::xml_form_store::exists(&name)
            && ask(hwnd, "XML 서식 등록", &format!("'{name}' 서식이 이미 있습니다. 바꿀까요?"), MB_YESNO | MB_ICONWARNING) != IDYES
        {
            return;
        }
        let bytes = self.preview.borrow().document_bytes(jueony_editor_native::DocumentFormat::Hwpx);
        let bytes = bytes.ok().and_then(|bytes| if empty { emptied(&bytes) } else { Some(bytes) });
        match bytes.map(|bytes| crate::xml_form_store::save(&name, &bytes)) {
            Some(Ok(())) => self.set_notice(hwnd, &format!("'{name}' 서식을 XML 서식마당에 저장했습니다.")),
            Some(Err(_)) => show_file_error(hwnd, "서식을 저장할 수 없습니다. 이름을 바꾸어 보세요."),
            None => self.set_notice(hwnd, "이 문서를 서식으로 저장할 수 없습니다."),
        }
    }

    /// XML 문서 열기: fills the open form whose root the file has, or a saved one in a new tab.
    pub(super) fn open_xml_document(&self, hwnd: HWND) {
        if !self.reading_command_ready(hwnd) {
            return;
        }
        let Some((_, xml)) = self.read_xml_file(hwnd, "XML 문서 열기", false) else { return };
        let root = match xml_schema::parse(&xml) {
            Ok(document) => document.root_element().tag_name().name().to_owned(),
            Err(error) => return show_file_error(hwnd, &error),
        };
        let fits = |preview: &Preview| preview.xml_form().is_some_and(|form| form.schema.root.name == root) && !preview.xml_form_fields().is_empty();
        let here = {
            let preview = self.preview.borrow();
            fits(&preview) && !preview.content_read_only()
        };
        if !here {
            let matching = crate::xml_form_store::list().into_iter().find(|form| {
                crate::xml_form_store::read(form).ok()
                    .and_then(|bytes| Preview::new_reviewed_document_copy(&bytes, jueony_editor_native::DocumentFormat::Hwpx).ok())
                    .is_some_and(|preview| fits(&preview))
            });
            let Some(matching) = matching else {
                return show_file_error(hwnd, &format!(
                    "최상위 요소가 {root}인 XML 서식이 없습니다. 서식 문서를 열어 두거나 XML 서식 만들기로 서식을 만든 뒤 다시 여세요.",
                ));
            };
            if !self.open_saved_xml_form(hwnd, &matching) {
                return;
            }
        }
        let (form, fields) = {
            let preview = self.preview.borrow();
            (preview.xml_form(), preview.xml_form_fields())
        };
        let Some(form) = form else { return };
        match xml_form::fill(&form.schema, &fields, &xml) {
            Ok(filling) => {
                let mut done = "XML 문서의 값을 서식에 넣었습니다.".to_owned();
                if filling.unplaced > 0 {
                    done.push_str(&format!(" 서식에 필드가 없는 값 {}개는 넣지 못했습니다.", filling.unplaced));
                }
                self.apply_xml_edits(hwnd, &filling.edits, &done);
            }
            Err(error) => show_file_error(hwnd, &error),
        }
    }

    /// XML 문서로 저장하기: the bound values as a new XML file, after telling what is wrong.
    pub(super) fn save_xml_document(&self, hwnd: HWND) {
        if !self.reading_command_ready(hwnd) {
            return;
        }
        let Some(form) = self.preview.borrow().xml_form() else { return self.set_notice(hwnd, NO_FORM) };
        let root = xml_form::items(&form.schema, &self.preview.borrow().xml_form_fields());
        let issues = xml_form::validate(&form.schema, &root);
        if !issues.is_empty() {
            let answer = ask(hwnd, "XML 문서로 저장하기", &format!(
                "스키마에 맞지 않는 값이 {}개 있습니다.\n{}: {}\n\n그대로 저장할까요? '아니요'를 누르면 유효성 검사 결과를 엽니다.",
                issues.len(), issues[0].place, issues[0].problem,
            ), MB_YESNOCANCEL | MB_ICONWARNING);
            match answer {
                IDYES => {}
                IDNO => return self.validate_xml_form(hwnd),
                _ => return,
            }
        }
        if !self.plain_copy_allowed(hwnd) {
            return;
        }
        let path = match self.with_dialog(hwnd, || save_exchange_file(hwnd, ExchangeFile::Xml)) {
            Ok(Some(path)) => path,
            Ok(None) => return,
            Err(error) => return show_file_error(hwnd, &error.to_string()),
        };
        match std::fs::write(&path, xml_form::to_xml(&form.schema, &root)) {
            Ok(()) => self.set_notice(hwnd, &format!("{}에 XML 문서를 저장했습니다.", path.display())),
            Err(_) => show_file_error(hwnd, "XML 문서를 저장할 수 없습니다."),
        }
    }

    /// 유효성 검사: what does not fit the schema, with 이동 to the field.
    pub(super) fn validate_xml_form(&self, hwnd: HWND) {
        if !self.reading_command_ready(hwnd) {
            return;
        }
        let Some(form) = self.preview.borrow().xml_form() else { return self.set_notice(hwnd, NO_FORM) };
        let root = xml_form::items(&form.schema, &self.preview.borrow().xml_form_fields());
        let issues = xml_form::validate(&form.schema, &root);
        if issues.is_empty() {
            return self.set_notice(hwnd, "유효성 검사: 모든 값이 스키마에 맞습니다.");
        }
        let rows = issues.iter().map(|issue| format!("{}: {}", issue.place, issue.problem)).collect();
        let note = format!("스키마에 맞지 않는 곳 {}개", issues.len());
        let chosen = self.with_dialog(hwnd, || dialogs::choose(hwnd, Choice {
            title: "유효성 검사", label: "검사 결과(&R):", rows, actions: &["이동(&G)"], several: false, note: &note,
        }));
        let Some((_, rows)) = chosen else { return };
        match rows.first().and_then(|row| issues.get(*row)).and_then(|issue| issue.key) {
            Some(key) => self.go_to_xml_field(hwnd, key),
            None => self.set_notice(hwnd, "이 값에는 문서에 연결한 필드가 없습니다."),
        }
    }

    fn go_to_xml_field(&self, hwnd: HWND, key: u32) {
        let there = self.preview.borrow_mut().go_to_xml_field(key);
        if there {
            self.finish_bookmark_navigation(hwnd, Ok(true));
        } else {
            self.set_notice(hwnd, "그 필드로 갈 수 없습니다.");
        }
    }

    /// The caret's field and the path it is bound to.
    fn caret_xml_field(&self, schema: &Schema) -> Option<(XmlFormField, NodePath)> {
        let field = self.preview.borrow().xml_field_under_caret()?;
        let path = schema.resolve(&field.name)?;
        Some((field, path))
    }

    /// 필드 생성: a new element or attribute and its field at the caret.
    pub(super) fn create_xml_field(&self, hwnd: HWND) {
        let Some(form) = self.editable_form(hwnd) else { return };
        let fields = self.preview.borrow().xml_form_fields();
        let (parents, rows) = group_rows(&form.schema, true);
        // The group of the caret's field comes up first.
        let near = self.caret_xml_field(&form.schema).map(|(_, path)| path[..path.len().saturating_sub(1)].to_vec());
        let start = near.and_then(|near| parents.iter().position(|path| *path == near)).unwrap_or(0);
        let taken = |parent: usize, name: &str| {
            parents.get(parent).and_then(|path| form.schema.node(path)).is_some_and(|node| node.children.iter().any(|child| child.name == name))
        };
        let Some((parent, node)) = self.with_dialog(hwnd, || dialogs::define_field(hwnd, "XML 필드 생성", &rows, start, None, &taken)) else { return };
        let Some(parent) = parents.get(parent) else { return };
        let element = !node.name.starts_with('@');
        if element && form.schema.node(parent).is_some_and(|group| !group.is_group())
            && ask(hwnd, "XML 필드 생성", "고른 요소에는 값이 있습니다. 필드를 넣으면 값 대신 다른 요소를 담는 그룹이 됩니다. 계속할까요?", MB_YESNO | MB_ICONQUESTION) != IDYES
        {
            return;
        }
        let name = node.name.clone();
        let Some((schema, path, moved)) = xml_form::add_node(&form.schema, parent, node) else { return };
        let changed = XmlForm { name: form.name.clone(), schema };
        let spec = changed.spec(&path, xml_form::free_key(&fields) + 1);
        let Some(edit) = spec.and_then(|spec| self.preview.borrow().xml_field_at_caret(spec)) else {
            return self.set_notice(hwnd, "필드는 본문이나 표 칸의 캐럿 자리에 넣습니다. 블록을 풀고 캐럿을 두세요.");
        };
        self.apply_schema(hwnd, &form, changed.schema, moved, vec![edit], &format!("XML 필드 {name}을(를) 만들었습니다."));
    }

    /// 필드 반복 and 필드 그룹 반복: one more of the caret's field or group after it.
    pub(super) fn repeat_xml_field(&self, hwnd: HWND, group: bool) {
        let Some(form) = self.editable_form(hwnd) else { return };
        let Some((field, path)) = self.caret_xml_field(&form.schema) else { return self.set_notice(hwnd, NO_FIELD) };
        let fields = self.preview.borrow().xml_form_fields();
        let root = xml_form::items(&form.schema, &fields);
        let target: NodePath = if group {
            // The innermost group that may come again, or else the innermost one.
            let groups: Vec<usize> = (1..path.len()).rev().collect();
            let repeats = groups.iter().find(|depth| form.schema.node(&path[..**depth]).is_some_and(Node::repeats));
            match repeats.or(groups.first()) {
                Some(depth) => path[..*depth].to_vec(),
                None => return self.set_notice(hwnd, "캐럿의 필드가 필드 그룹에 들어 있지 않습니다. 필드 그룹 설정으로 먼저 묶으세요."),
            }
        } else {
            path
        };
        let Some(node) = form.schema.node(&target).filter(|node| !node.name.starts_with('@') && !target.is_empty()) else {
            return self.set_notice(hwnd, "속성과 최상위 요소는 한 번만 있을 수 있습니다.");
        };
        let Some((_, item)) = xml_form::instance_of(&form.schema, &root, field.key, Some(target.as_slice())) else { return self.set_notice(hwnd, NO_FIELD) };
        let mut edits = Vec::new();
        if !node.repeats() {
            let name = node.name.clone();
            if ask(hwnd, "XML 필드 반복", &format!("{name}은(는) 한 번만 나오는 요소입니다. 여러 번 나올 수 있게 바꾸고 반복할까요?"), MB_YESNO | MB_ICONQUESTION) != IDYES {
                return;
            }
            let mut changed = form.clone();
            if let Some(node) = changed.schema.node_mut(&target) {
                node.max = None;
            }
            edits.push(changed.template());
            edits.extend(changed.renames(&form.schema, &fields, |path| Some(path.clone())));
        }
        let keys = item.all_keys();
        let next = xml_form::free_key(&fields);
        let copy: Vec<u32> = (1..=keys.len() as u32).map(|index| next + index).collect();
        let first = copy.first().copied();
        edits.push(XmlFormEdit::Duplicate { keys, copies: vec![copy] });
        if self.apply_xml_edits(hwnd, &edits, if group { "필드 그룹을 한 번 더 넣었습니다." } else { "필드를 한 번 더 넣었습니다." }) {
            if let Some(first) = first {
                self.go_to_xml_field(hwnd, first);
            }
        }
    }

    /// 필드 종류 바꾸기: the type and limits of the caret's field.
    pub(super) fn change_xml_field_type(&self, hwnd: HWND) {
        let Some(form) = self.editable_form(hwnd) else { return };
        let Some((_, path)) = self.caret_xml_field(&form.schema) else { return self.set_notice(hwnd, NO_FIELD) };
        let Some(node) = form.schema.node(&path) else { return };
        let parent = form.schema.node(&path[..path.len().saturating_sub(1)]).map_or("", |parent| parent.name.as_str()).to_owned();
        let chosen = self.with_dialog(hwnd, || dialogs::define_field(hwnd, "XML 필드 종류 바꾸기", &[parent], 0, Some(node), &|_, _| false));
        let Some((_, node)) = chosen else { return };
        let done = format!("XML 필드 {}의 종류를 {}(으)로 바꿨습니다.", node.name, node.kind_text());
        let mut schema = form.schema.clone();
        let Some(place) = schema.node_mut(&path) else { return };
        *place = node;
        self.apply_schema(hwnd, &form, schema, |path| Some(path.clone()), Vec::new(), &done);
    }

    /// 필드 삭제: the caret's field, and its element too when asked.
    pub(super) fn delete_xml_field(&self, hwnd: HWND) {
        let Some(form) = self.editable_form(hwnd) else { return };
        let Some((field, path)) = self.caret_xml_field(&form.schema) else { return self.set_notice(hwnd, NO_FIELD) };
        let Some(node) = form.schema.node(&path) else { return };
        let name = node.name.clone();
        let answer = ask(hwnd, "XML 필드 삭제", &format!(
            "{name} 필드를 문서에서 지웁니다. XML 서식에서도 {name} 요소를 없앨까요?\n\n'아니요'를 누르면 필드만 지우고 요소는 서식에 남깁니다.",
        ), MB_YESNOCANCEL | MB_ICONQUESTION);
        match answer {
            IDYES if path.is_empty() => self.set_notice(hwnd, "최상위 요소는 서식에서 없앨 수 없습니다."),
            IDYES => {
                let fields = self.preview.borrow().xml_form_fields();
                let removed = fields.iter().filter(|other| form.schema.resolve(&other.name).as_ref() == Some(&path))
                    .map(|other| XmlFormEdit::RemoveField { key: other.key }).collect();
                let Some((schema, moved)) = xml_form::remove_node(&form.schema, &path) else { return };
                self.apply_schema(hwnd, &form, schema, moved, removed, &format!("XML 필드 {name}과(와) 그 요소를 지웠습니다."));
            }
            IDNO => {
                self.apply_xml_edits(hwnd, &[XmlFormEdit::RemoveField { key: field.key }], &format!("XML 필드 {name}을(를) 지웠습니다."));
            }
            _ => {}
        }
    }

    /// 필드 그룹 설정: elements of one group become a group of their own.
    pub(super) fn set_xml_group(&self, hwnd: HWND) {
        let Some(form) = self.editable_form(hwnd) else { return };
        let fields = self.preview.borrow().xml_form_fields();
        let nodes: Vec<(NodePath, Node)> = form.schema.nodes().into_iter().skip(1).filter(|(_, node)| !node.name.starts_with('@'))
            .map(|(path, node)| (path, node.clone())).collect();
        let rows = nodes.iter().map(|(path, node)| tree_row(&form.schema, path, node, &fields)).collect();
        let chosen = self.with_dialog(hwnd, || dialogs::choose(hwnd, Choice {
            title: "XML 필드 그룹 설정", label: "묶을 요소(&E):", rows, actions: &["묶기(&G)"], several: true,
            note: "같은 그룹에 나란히 있는 요소를 여러 개 고릅니다. 여러 번 나오는 그룹은 필드가 있는 표의 줄이나 문단을 되풀이합니다.",
        }));
        let Some((_, rows)) = chosen else { return };
        let picked: Vec<&NodePath> = rows.iter().filter_map(|row| nodes.get(*row)).map(|(path, _)| path).collect();
        let parent = picked.first().and_then(|path| path.split_last()).map(|(_, parent)| parent.to_vec());
        let Some(parent) = parent.filter(|parent| picked.iter().all(|path| path.len() == parent.len() + 1 && path.starts_with(parent))) else {
            return self.set_notice(hwnd, "같은 그룹에 바로 들어 있는 요소만 함께 묶을 수 있습니다.");
        };
        let members: Vec<usize> = picked.iter().filter_map(|path| path.last().copied()).collect();
        let Some((name, repeats)) = self.with_dialog(hwnd, || {
            dialogs::name(hwnd, "XML 필드 그룹 설정", "그룹 이름(&N):", "그룹", Some(("여러 번 나올 수 있음(&M)", true)))
        }) else { return };
        if !xml_schema::valid_name(&name) {
            return self.set_notice(hwnd, "그룹 이름은 글자나 _로 시작하고 빈칸이 없어야 합니다.");
        }
        match xml_form::group_members(&form.schema, &parent, &members, &name, repeats) {
            Some((schema, moved)) => {
                self.apply_schema(hwnd, &form, schema, moved, Vec::new(), &format!("필드 그룹 {name}을(를) 만들었습니다."));
            }
            None => self.set_notice(hwnd, "그 자리에 같은 이름의 요소가 있거나 묶을 수 없는 요소입니다."),
        }
    }

    /// The groups of the form to choose from; `None` when cancelled or there is none.
    fn choose_group(&self, hwnd: HWND, form: &XmlForm, title: &str, action: &str, note: &str) -> Option<NodePath> {
        let root = xml_form::items(&form.schema, &self.preview.borrow().xml_form_fields());
        let groups: Vec<(NodePath, String)> = form.schema.nodes().into_iter().filter(|(path, node)| !path.is_empty() && node.is_group()).map(|(path, node)| {
            let count = xml_form::instances(&root, &path).len();
            let row = format!("{}{} ({}) - 문서에 {count}번", "    ".repeat(path.len() - 1), node.name, node.kind_text());
            (path, row)
        }).collect();
        if groups.is_empty() {
            self.set_notice(hwnd, "XML 서식에 필드 그룹이 없습니다.");
            return None;
        }
        // The caret's group comes first in the list, so it is the one chosen at first.
        let near = self.caret_xml_field(&form.schema).map(|(_, path)| path);
        let mut groups = groups;
        if let Some(at) = near.and_then(|near| groups.iter().rposition(|(path, _)| near.starts_with(path))) {
            groups[..=at].rotate_right(1);
        }
        let rows = groups.iter().map(|(_, row)| row.clone()).collect();
        let chosen = self.with_dialog(hwnd, || dialogs::choose(hwnd, Choice { title, label: "필드 그룹(&G):", rows, actions: &[action], several: false, note }));
        let (_, rows) = chosen?;
        rows.first().and_then(|row| groups.get(*row)).map(|(path, _)| path.clone())
    }

    /// 필드 그룹 해제: the group's elements go back into the group around it.
    pub(super) fn release_xml_group(&self, hwnd: HWND) {
        let Some(form) = self.editable_form(hwnd) else { return };
        let Some(path) = self.choose_group(hwnd, &form, "XML 필드 그룹 해제", "해제(&U)", "그룹만 풀고 문서의 필드와 값은 그대로 둡니다. 그룹의 속성은 없어집니다.") else { return };
        match xml_form::ungroup(&form.schema, &path) {
            Some((schema, moved)) => {
                self.apply_schema(hwnd, &form, schema, moved, Vec::new(), "필드 그룹을 풀었습니다.");
            }
            None => self.set_notice(hwnd, "바깥 그룹에 같은 이름의 요소가 있어 풀 수 없습니다."),
        }
    }

    /// 필드 그룹 표시: goes to a group; the next one each time the caret is in it already.
    pub(super) fn show_xml_group(&self, hwnd: HWND) {
        if !self.reading_command_ready(hwnd) {
            return;
        }
        let Some(form) = self.preview.borrow().xml_form() else { return self.set_notice(hwnd, NO_FORM) };
        let Some(path) = self.choose_group(hwnd, &form, "XML 필드 그룹 표시", "이동(&G)", "고른 그룹의 첫 필드로 갑니다. 캐럿이 그 그룹에 있으면 다음 번째로 갑니다.") else { return };
        let root = xml_form::items(&form.schema, &self.preview.borrow().xml_form_fields());
        let found = xml_form::instances(&root, &path);
        let now = self.caret_xml_field(&form.schema).and_then(|(field, _)| found.iter().position(|item| item.all_keys().contains(&field.key)));
        let next = now.map_or(0, |now| (now + 1) % found.len().max(1));
        match found.get(next).and_then(|item| item.all_keys().first().copied()) {
            Some(key) => {
                self.go_to_xml_field(hwnd, key);
                let name = form.schema.node(&path).map_or("", |node| node.name.as_str());
                self.set_notice(hwnd, &format!("필드 그룹 {name}: {}번 가운데 {}번째", found.len(), next + 1));
            }
            None => self.set_notice(hwnd, "이 그룹에는 문서에 연결한 필드가 없습니다."),
        }
    }

    /// 필드 그룹 삭제: the rows or paragraphs of the caret's repetition.
    pub(super) fn delete_xml_group(&self, hwnd: HWND) {
        let Some(form) = self.editable_form(hwnd) else { return };
        let Some((field, path)) = self.caret_xml_field(&form.schema) else { return self.set_notice(hwnd, NO_FIELD) };
        let root = xml_form::items(&form.schema, &self.preview.borrow().xml_form_fields());
        let depth = (1..path.len()).rev().find(|depth| form.schema.node(&path[..*depth]).is_some_and(Node::repeats)).or_else(|| path.len().checked_sub(1)).filter(|depth| *depth > 0);
        let Some(target) = depth.map(|depth| path[..depth].to_vec()) else {
            return self.set_notice(hwnd, "캐럿의 필드가 필드 그룹에 들어 있지 않습니다.");
        };
        let Some((_, item)) = xml_form::instance_of(&form.schema, &root, field.key, Some(target.as_slice())) else { return };
        let count = xml_form::instances(&root, &target).len();
        let name = form.schema.node(&target).map_or("", |node| node.name.as_str());
        let text = if count > 1 {
            format!("필드 그룹 {name}의 이 번째 줄이나 문단을 모두 지울까요?")
        } else {
            format!("필드 그룹 {name}은(는) 문서에 하나뿐입니다. 들어 있는 줄이나 문단을 지울까요? 지우면 이 그룹을 다시 넣어야 합니다.")
        };
        if ask(hwnd, "XML 필드 그룹 삭제", &text, MB_YESNO | MB_ICONQUESTION) == IDYES {
            self.apply_xml_edits(hwnd, &[XmlFormEdit::DeleteUnit { keys: item.all_keys() }], &format!("필드 그룹 {name}을(를) 지웠습니다."));
        }
    }
}

/// The form with every bound field emptied, and repetitions after the first one taken out.
fn emptied(hwpx: &[u8]) -> Option<Vec<u8>> {
    let format = jueony_editor_native::DocumentFormat::Hwpx;
    let mut preview = Preview::new_reviewed_document_copy(hwpx, format).ok()?;
    let form = preview.xml_form()?;
    let blank = format!("<{0}/>", form.schema.root.name);
    let filling = xml_form::fill(&form.schema, &preview.xml_form_fields(), &blank).ok()?;
    preview.edit_xml_form(&filling.edits).ok()?;
    preview.document_bytes(format).ok()
}
