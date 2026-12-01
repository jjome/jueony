use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde_json::{Value, json};

use super::*;
use crate::macro_store::MacroStore;
use crate::workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceId, WorkspaceStore};
use crate::{DocumentFormat, FileError, Paragraph, ReplaceText, TextPosition, TextRange};

const FORMATS: [(DocumentFormat, &str); 2] = [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")];

fn new_workspace(directory: &Path, name: &str) -> WorkspaceId {
    let mut store = WorkspaceStore::open(directory).unwrap();
    match store.apply(WorkspaceCommand::CreateWorkspace { name }).unwrap() {
        WorkspaceChange::WorkspaceCreated(id) => id,
        _ => panic!("expected workspace creation"),
    }
}

fn write_form(path: &Path, rows: &[&str]) -> Vec<u8> {
    let mut editor = crate::open();
    let mut version = editor.create_document().unwrap();
    let mut paragraph = Paragraph { section: 0, index: 0 };
    for (index, row) in rows.iter().enumerate() {
        if index != 0 {
            let split = editor.split_paragraph(version, TextPosition { paragraph, byte: rows[index - 1].len() }).unwrap();
            version = split.version;
            paragraph = split.caret.paragraph;
        }
        version = editor.replace_text(ReplaceText {
            version, range: TextRange { paragraph, bytes: 0..0 }, replacement: *row,
        }).unwrap();
    }
    editor.save_new_file(version, path.to_owned()).unwrap();
    fs::read(path).unwrap()
}

fn label(name: &str) -> TemplateLabel {
    TemplateLabel { name: name.to_owned(), agency: "합성 기관".to_owned(), kind: BusinessTemplateKind::OfficialLetter }
}

fn letter_values() -> BTreeMap<String, String> {
    [
        ("기관명", "합성 기관"), ("수신", "수신 부서장"), ("제목", "연습 협조 요청"),
        ("요청 내용", "합성 자료를 검토해 주시기 바랍니다."), ("붙임", "검토 자료 1부"),
        ("부서", "기록팀"), ("담당자", "담당자 갑"), ("연락처", "000-0000-0000"),
        ("문서번호", "기록팀-0001"), ("시행일", "2026. 12. 1."),
    ].into_iter().map(|(name, value)| (name.to_owned(), value.to_owned())).collect()
}

const FILLED_LETTER: [&str; 9] = [
    SYNTHETIC_FORM_NOTICE,
    "합성 기관",
    "수신: 수신 부서장",
    "제목: 연습 협조 요청",
    "합성 자료를 검토해 주시기 바랍니다.",
    "붙임: 검토 자료 1부",
    "담당: 기록팀 담당자 갑 (000-0000-0000)",
    "시행: 기록팀-0001 · 2026. 12. 1.",
    "발신: 합성 기관 기록팀",
];

fn agency_facts() -> BTreeMap<String, String> {
    letter_values().into_iter()
        .filter(|(name, _)| ["기관명", "부서", "담당자", "연락처"].contains(&name.as_str())).collect()
}

#[test]
fn n040_synthetic_official_letter_declares_plain_and_narrative_fields_in_both_formats() {
    for (format, extension) in FORMATS {
        let scratch = tempfile::tempdir().unwrap();
        let path = scratch.path().join(format!("synthetic.{extension}"));
        fs::write(&path, synthetic_official_letter(format).unwrap()).unwrap();
        let form = InspectedForm::open(path.clone()).unwrap();
        assert_eq!(form.format(), format);
        let mut expected: Vec<_> = letter_values().into_keys().collect();
        expected.sort();
        let fields = form.fields();
        assert_eq!(fields.iter().map(|field| field.name().to_owned()).collect::<Vec<_>>(), expected);
        let narrative: Vec<_> = fields.iter().filter(|field| field.narrative()).map(TemplateField::name).collect();
        assert_eq!(narrative, ["요청 내용"]);

        let saved = scratch.path().join(format!("saved.{extension}"));
        assert_eq!(save_synthetic_official_letter(saved.clone()).unwrap().format, format);
        assert!(matches!(save_synthetic_official_letter(saved.clone()), Err(FileError::TargetExists)));
        let mut reopened = crate::open();
        let version = reopened.open_file(saved).unwrap();
        for (index, row) in SYNTHETIC_OFFICIAL_LETTER_ROWS.into_iter().enumerate() {
            assert_eq!(reopened.paragraph(version, Paragraph { section: 0, index }).unwrap(), row);
        }
    }
}

#[test]
fn n040_template_registers_prefills_reviews_and_saves_a_copy_in_both_formats() {
    for (format, extension) in FORMATS {
        let scratch = tempfile::tempdir().unwrap();
        let profile = scratch.path().join("templates");
        fs::create_dir(&profile).unwrap();
        let workspace = new_workspace(scratch.path(), "합성 업무");
        let other = new_workspace(scratch.path(), "다른 업무");
        let source = scratch.path().join(format!("letter.{extension}"));
        save_synthetic_official_letter(source.clone()).unwrap();
        let original = fs::read(&source).unwrap();

        let store = BusinessTemplateStore::open(&profile).unwrap();
        assert!(store.list(workspace).unwrap().is_empty());
        assert_eq!(fs::read_dir(&profile).unwrap().count(), 0);
        let inspected = InspectedForm::open(source.clone()).unwrap();
        let registered = store.register(workspace, &label("연습 공문"), &inspected).unwrap();
        assert!(matches!(store.register(workspace, &label("연습 공문"), &inspected), Err(BusinessTemplateError::NameInUse)));
        assert!(matches!(
            store.register(workspace, &label(" 앞 공백"), &inspected), Err(BusinessTemplateError::InvalidName)
        ));
        assert!(store.list(other).unwrap().is_empty());
        assert_eq!(registered.fields().len(), 10);
        assert!(registered.defaults().is_empty());

        let narrative = BTreeMap::from([("요청 내용".to_owned(), "매번 다른 내용".to_owned())]);
        assert!(matches!(store.save_defaults(&registered, &narrative),
            Err(BusinessTemplateError::InvalidDefault(name)) if name == "요청 내용"));
        let unknown = BTreeMap::from([("없는 항목".to_owned(), "값".to_owned())]);
        assert!(matches!(store.save_defaults(&registered, &unknown), Err(BusinessTemplateError::InvalidDefault(_))));
        let marker = BTreeMap::from([("기관명".to_owned(), "{{기관명}}".to_owned())]);
        assert!(matches!(store.save_defaults(&registered, &marker), Err(BusinessTemplateError::InvalidDefault(_))));
        let template = store.save_defaults(&registered, &agency_facts()).unwrap();
        assert!(matches!(store.save_defaults(&registered, &agency_facts()), Err(BusinessTemplateError::ChangedTemplate)));

        let listed = BusinessTemplateStore::open(&profile).unwrap().list(workspace).unwrap();
        assert!(listed.len() == 1 && listed[0] == template);
        assert_eq!(listed[0].defaults(), &agency_facts());
        assert_eq!(listed[0].agency(), "합성 기관");
        assert_eq!(listed[0].kind().label(), "공문");
        assert_eq!(fs::read(&source).unwrap(), original);

        let fill = |values: &BTreeMap<String, String>| {
            let form = template.open_form().unwrap();
            assert_eq!(form.format(), format);
            let lines = template.fill_lines(&form);
            assert!(lines.contains("기관명=합성 기관") && lines.contains("연락처=000-0000-0000"));
            assert!(lines.split("\r\n").any(|line| line == "제목="));
            assert!(form.parse_values(&lines).is_err());
            let input = values.iter().map(|(name, value)| format!("{name}={value}")).collect::<Vec<_>>().join("\r\n");
            assert_eq!(&form.parse_values(&input).unwrap(), values);
            let review = form.preview(values).unwrap();
            let (before, after) = review.text();
            let sheet = TemplateReviewSheet::build(&template, format, values, before, after);
            (review, sheet)
        };
        let values = letter_values();
        let (review, sheet) = fill(&values);
        assert!(sheet.blocking().is_empty());
        assert_eq!(sheet.filled(), FILLED_LETTER.join("\r\n"));
        assert!(sheet.summary().contains("업무 템플릿: 연습 공문") && sheet.summary().contains("· 통과: 항목 10개 입력"));
        assert!(sheet.summary().ends_with(&SYNTHETIC_OFFICIAL_LETTER_ROWS.join("\r\n")));
        for row in sheet.rows() {
            let expected = if agency_facts().contains_key(&row.name) {
                TemplateFieldSource::SavedDefault
            } else {
                TemplateFieldSource::Entered
            };
            assert_eq!(row.source, expected, "{}", row.name);
            assert_eq!(row.narrative, row.name == "요청 내용");
        }
        let mut candidates = values.clone();
        candidates.remove("요청 내용");
        assert_eq!(template.defaults_from_values(&values), candidates);
        let lines = template.default_lines(None);
        assert!(lines.contains("부서=기록팀") && lines.contains("제목=") && !lines.contains("요청 내용"));
        assert_eq!(template.parse_default_lines(&lines).unwrap(), agency_facts());
        assert_eq!(template.parse_default_lines(&template.default_lines(Some(&candidates))).unwrap(), candidates);
        assert_eq!(template.suggested_defaults(&values), None);
        assert_eq!(registered.suggested_defaults(&values), Some(candidates.clone()));
        let mut moved = values.clone();
        moved.insert("부서".to_owned(), "총무팀".to_owned());
        moved.insert("제목".to_owned(), "다른 제목".to_owned());
        let mut expected = agency_facts();
        expected.insert("부서".to_owned(), "총무팀".to_owned());
        assert_eq!(template.suggested_defaults(&moved), Some(expected));
        for rejected in ["요청 내용=매번 다른 내용", "없는 항목=", "부서=기록팀\r\n부서=총무팀", "등호 없는 줄"] {
            assert!(matches!(template.parse_default_lines(rejected), Err(BusinessTemplateError::InvalidDefault(_))), "{rejected}");
        }
        drop(review);
        assert_eq!(fs::read(&source).unwrap(), original);

        // The same template and values reproduce the same result fingerprint. A changed value does not.
        let (review, repeated) = fill(&values);
        assert_eq!(repeated.fingerprint(), sheet.fingerprint());
        assert_eq!(repeated.fingerprint_label().len(), 16);
        let mut edited = values.clone();
        edited.insert("부서".to_owned(), "총무팀".to_owned());
        let (_, changed) = fill(&edited);
        assert_ne!(changed.fingerprint(), sheet.fingerprint());
        assert!(changed.rows().iter().any(|row| row.name == "부서" && row.source == TemplateFieldSource::ChangedDefault));
        assert!(changed.notes().iter().any(|note| note.contains("부서")));

        let occupied = scratch.path().join(format!("occupied.{extension}"));
        fs::write(&occupied, b"existing").unwrap();
        let target = scratch.path().join(format!("copy.{extension}"));
        let mut approved = review.approve();
        assert_eq!(approved.save_new_file(occupied.clone()), Err(FileError::TargetExists));
        assert_eq!(approved.save_new_file(source.clone()), Err(FileError::TargetExists));
        assert_eq!(fs::read(&occupied).unwrap(), b"existing");
        assert_eq!(approved.save_new_file(target.clone()).unwrap().format, format);
        let mut reopened = crate::open();
        let version = reopened.open_file(target).unwrap();
        for (index, row) in FILLED_LETTER.into_iter().enumerate() {
            assert_eq!(reopened.paragraph(version, Paragraph { section: 0, index }).unwrap(), row);
        }
        assert_eq!(fs::read(&source).unwrap(), original);
        assert!(BusinessTemplateStore::open(&profile).unwrap().list(workspace).unwrap()[0] == template);
    }
}

#[test]
fn n040_changed_replaced_or_missing_form_is_refused_until_it_is_linked_again() {
    for (_, extension) in FORMATS {
        let scratch = tempfile::tempdir().unwrap();
        let profile = scratch.path().join("templates");
        fs::create_dir(&profile).unwrap();
        let workspace = new_workspace(scratch.path(), "합성 업무");
        let source = scratch.path().join(format!("letter.{extension}"));
        let original = write_form(&source, &["{{기관명}} 안내", "담당 {{담당자}} · {{본문:안내}}"]);
        let store = BusinessTemplateStore::open(&profile).unwrap();
        let template = store.register(workspace, &label("안내문"), &InspectedForm::open(source.clone()).unwrap()).unwrap();
        let facts = BTreeMap::from([
            ("기관명".to_owned(), "합성 기관".to_owned()), ("담당자".to_owned(), "담당자 갑".to_owned()),
        ]);
        let template = store.save_defaults(&template, &facts).unwrap();
        assert!(template.open_form().is_ok());

        // Same bytes at the same path, but a different file.
        let retired = scratch.path().join(format!("retired.{extension}"));
        fs::rename(&source, &retired).unwrap();
        fs::copy(&retired, &source).unwrap();
        assert_eq!(fs::read(&source).unwrap(), original);
        assert!(matches!(template.open_form(), Err(BusinessTemplateError::ChangedForm)));
        assert!(matches!(template.open_original(), Err(BusinessTemplateError::ChangedForm)));
        fs::remove_file(&source).unwrap();
        assert!(matches!(template.open_form(), Err(BusinessTemplateError::MissingForm)));
        fs::rename(&retired, &source).unwrap();
        assert!(template.open_form().is_ok());

        // An edited form keeps its path but not its reviewed bytes.
        let edited = scratch.path().join(format!("edited.{extension}"));
        write_form(&edited, &["{{기관명}} 알림", "문의 {{연락처}}"]);
        fs::rename(&source, &retired).unwrap();
        fs::rename(&edited, &source).unwrap();
        assert!(matches!(template.open_form(), Err(BusinessTemplateError::ChangedForm)));

        let relinked = store.relink(&template, &InspectedForm::open(source.clone()).unwrap()).unwrap();
        assert_eq!(relinked.fields().iter().map(TemplateField::name).collect::<Vec<_>>(), ["기관명", "연락처"]);
        assert_eq!(relinked.defaults(), &BTreeMap::from([("기관명".to_owned(), "합성 기관".to_owned())]));
        assert_eq!(relinked.name(), "안내문");
        assert!(relinked.open_form().is_ok());
        assert!(matches!(store.save_defaults(&template, &facts), Err(BusinessTemplateError::ChangedTemplate)));
        assert!(matches!(store.remove(&template), Err(BusinessTemplateError::ChangedTemplate)));

        let plain = scratch.path().join(format!("plain.{extension}"));
        write_form(&plain, &["자리표식이 없는 문서"]);
        assert!(matches!(InspectedForm::open(plain), Err(BusinessTemplateError::Form(_))));
        assert!(matches!(
            InspectedForm::open(scratch.path().join(format!("none.{extension}"))), Err(BusinessTemplateError::MissingForm)
        ));

        // A catalog whose recorded field list no longer matches the linked bytes is not filled.
        let snapshot = profile.join(format!("business-templates-{}.json", workspace.get()));
        let mut saved: Value = serde_json::from_slice(&fs::read(&snapshot).unwrap()).unwrap();
        saved["templates"][0]["fields"] = json!([{"name": "기관명", "narrative": false}]);
        fs::write(&snapshot, serde_json::to_vec(&saved).unwrap()).unwrap();
        let drifted = store.list(workspace).unwrap().remove(0);
        assert!(matches!(drifted.open_form(), Err(BusinessTemplateError::ChangedFields)));
    }
}

#[test]
fn r11_business_templates_keep_their_own_workspace_snapshot_beside_macro_definitions() {
    let scratch = tempfile::tempdir().unwrap();
    let profile = scratch.path().join("definitions");
    fs::create_dir(&profile).unwrap();
    let first = new_workspace(scratch.path(), "첫 업무");
    let second = new_workspace(scratch.path(), "둘째 업무");
    let source = scratch.path().join("letter.hwpx");
    save_synthetic_official_letter(source.clone()).unwrap();

    let macros = MacroStore::open(&profile).unwrap();
    macros.save(first, "기존 치환", "원문", "유지").unwrap();
    let macro_path = profile.join(format!("macro-definitions-{}.json", first.get()));
    let macro_bytes = fs::read(&macro_path).unwrap();

    let store = BusinessTemplateStore::open(&profile).unwrap();
    let inspected = InspectedForm::open(source.clone()).unwrap();
    let letter = store.register(first, &label("공문"), &inspected).unwrap();
    let plan = store.register(first, &TemplateLabel {
        name: "계획".to_owned(), agency: String::new(), kind: BusinessTemplateKind::Plan,
    }, &inspected).unwrap();
    let elsewhere = store.register(second, &label("공문"), &inspected).unwrap();
    assert_eq!(store.list(first).unwrap().iter().map(BusinessTemplate::name).collect::<Vec<_>>(), ["계획", "공문"]);
    assert!(store.list(second).unwrap() == [elsewhere.clone()]);
    assert_eq!(fs::read(&macro_path).unwrap(), macro_bytes);
    assert!(macros.list(first).unwrap().iter().all(|definition| definition.local_template().is_none()));

    let snapshot = profile.join(format!("business-templates-{}.json", first.get()));
    let saved: Value = serde_json::from_slice(&fs::read(&snapshot).unwrap()).unwrap();
    assert_eq!(saved["schema"], json!(1));
    assert_eq!(saved["workspace"], json!(first));
    assert_eq!(saved["templates"][0]["name"], json!("계획"));
    assert_eq!(saved["templates"][0]["kind"], json!("plan"));
    assert!(saved["templates"][0].get("agency").is_none() && saved["templates"][0].get("defaults").is_none());
    assert_eq!(saved["templates"][1]["agency"], json!("합성 기관"));

    // `letter` was listed before `plan` was added, so it no longer names the current catalog.
    assert!(matches!(store.relabel(&letter, &label("새 이름")), Err(BusinessTemplateError::ChangedTemplate)));
    let listed = store.list(first).unwrap();
    assert!(matches!(store.relabel(&listed[1], &TemplateLabel { name: "계획".to_owned(), ..label("공문") }),
        Err(BusinessTemplateError::NameInUse)));
    let renamed = store.relabel(&listed[1], &TemplateLabel {
        name: "가 공문".to_owned(), agency: "다른 합성 기관".to_owned(), kind: BusinessTemplateKind::Other,
    }).unwrap();
    assert_eq!((renamed.name(), renamed.agency(), renamed.kind()), ("가 공문", "다른 합성 기관", BusinessTemplateKind::Other));
    assert_eq!(renamed.form_path(), letter.form_path());
    let listed = store.list(first).unwrap();
    assert_eq!(listed.iter().map(BusinessTemplate::name).collect::<Vec<_>>(), ["가 공문", "계획"]);
    assert!(matches!(store.remove(&plan), Err(BusinessTemplateError::ChangedTemplate)));
    assert!(store.remove(&listed[1]).unwrap());
    assert!(!store.remove(&listed[1]).unwrap());
    assert_eq!(store.list(first).unwrap().len(), 1);
    assert!(store.list(second).unwrap() == [elsewhere]);
    assert_eq!(fs::read(&macro_path).unwrap(), macro_bytes);
    assert!(source.exists());

    let mut future = saved.clone();
    future["schema"] = json!(99);
    fs::write(&snapshot, serde_json::to_vec(&future).unwrap()).unwrap();
    assert!(matches!(store.list(first), Err(BusinessTemplateError::UnsupportedSchema(99))));
    let mut foreign = saved;
    foreign["workspace"] = json!(second);
    fs::write(&snapshot, serde_json::to_vec(&foreign).unwrap()).unwrap();
    assert!(matches!(store.list(first), Err(BusinessTemplateError::CorruptSnapshot)));
    assert!(matches!(store.register(first, &label("거절"), &inspected), Err(BusinessTemplateError::CorruptSnapshot)));
}

#[test]
fn r11_macro_definition_links_a_form_only_through_the_form_link_boundary() {
    for (_, extension) in FORMATS {
        let scratch = tempfile::tempdir().unwrap();
        let profile = scratch.path().join("definitions");
        fs::create_dir(&profile).unwrap();
        let workspace = new_workspace(scratch.path(), "합성 업무");
        let source = scratch.path().join(format!("linked.{extension}"));
        let original = write_form(&source, &["부서: DEPT"]);
        let macros = MacroStore::open(&profile).unwrap();
        let definition = macros.save(workspace, "부서 치환", "DEPT", "${department}").unwrap();
        let snapshot = profile.join(format!("macro-definitions-{}.json", workspace.get()));
        let v1 = fs::read(&snapshot).unwrap();

        let (form, link) = form_link::inspect_candidate(source.clone()).unwrap();
        assert!(form_link::storable(&link));
        assert!(matches!(form_link::hold_reviewed(None), Ok(None)));
        assert!(matches!(form_link::hold_reviewed(Some((&form, &link))), Ok(Some(_))));
        assert!(form_link::open_linked(&link).is_ok());

        let linked = macros.set_local_template(workspace, &definition, Some((&form, &link))).unwrap();
        assert_eq!(linked.local_template(), Some(&link));
        let saved: Value = serde_json::from_slice(&fs::read(&snapshot).unwrap()).unwrap();
        assert_eq!(saved["schema"], json!(2));
        assert_eq!(saved["definitions"][0]["local_template"], serde_json::to_value(&link).unwrap());
        assert!(MacroStore::open(&profile).unwrap().list(workspace).unwrap() == [linked.clone()]);
        assert_eq!(fs::read(&source).unwrap(), original);

        // The same bytes in another file are not the reviewed form for either side of the boundary.
        let retired = scratch.path().join(format!("retired.{extension}"));
        fs::rename(&source, &retired).unwrap();
        fs::copy(&retired, &source).unwrap();
        assert_eq!(form_link::open_linked(&link).err(), Some(FileError::ExternalChange));
        let (replaced, _) = form_link::inspect_candidate(source.clone()).unwrap();
        assert_eq!(form_link::hold_reviewed(Some((&replaced, &link))).err(), Some(FileError::ExternalChange));
        assert!(matches!(
            macros.set_local_template(workspace, &linked, Some((&replaced, &link))),
            Err(crate::macro_store::MacroStoreError::ChangedTemplate)
        ));
        assert!(MacroStore::open(&profile).unwrap().list(workspace).unwrap() == [linked.clone()]);

        // Detaching restores the exact native v1 definition bytes.
        let detached = macros.set_local_template(workspace, &linked, None).unwrap();
        assert!(detached.local_template().is_none());
        assert_eq!(fs::read(&snapshot).unwrap(), v1);
    }
}

#[test]
fn r11_macro_definition_form_copy_is_built_through_the_form_copy_boundary() {
    for (format, extension) in FORMATS {
        let scratch = tempfile::tempdir().unwrap();
        let source = scratch.path().join(format!("form.{extension}"));
        let original = write_form(&source, &["부서: DEPT · 확인"]);
        let open = || form_copy::open_source(source.clone()).unwrap();
        let values = BTreeMap::from([("department".to_owned(), "기록팀 = 값 $".to_owned())]);

        assert_eq!(
            form_copy::replacement_form(open(), "DEPT", "${department}", &BTreeMap::from([("1bad".to_owned(), String::new())])).err(),
            Some(form_copy::ReplacementFormError::Variable("1bad".to_owned())),
        );
        assert_eq!(
            form_copy::replacement_form(open(), "", "${department}", &values).err(),
            Some(form_copy::ReplacementFormError::Replacement),
        );
        let form = form_copy::replacement_form(open(), "DEPT", "${department}", &values).unwrap();
        form.verify_source().unwrap();
        let review = form.preview(&values).unwrap();
        let paragraph = Paragraph { section: 0, index: 0 };
        let expected = "부서: 기록팀 = 값 $ · 확인";
        assert_eq!(review.paragraph(paragraph).unwrap(), expected);
        assert_eq!(fs::read(&source).unwrap(), original);

        let target = scratch.path().join(format!("copy.{extension}"));
        let mut approved = review.approve();
        assert_eq!(approved.save_new_file(source.clone()), Err(FileError::TargetExists));
        assert_eq!(approved.save_new_file(target.clone()).unwrap().format, format);
        let mut reopened = crate::open();
        let version = reopened.open_file(target).unwrap();
        assert_eq!(reopened.paragraph(version, paragraph).unwrap(), expected);
        assert_eq!(fs::read(&source).unwrap(), original);

        let missing = form_copy::replacement_form(open(), "없는 문구", "${department}", &values).unwrap();
        assert_eq!(missing.preview(&values).err(), Some(crate::macro_replay::ReplayError::MissingMatch));
        assert!(matches!(form_copy::open_source(scratch.path().join(format!("none.{extension}"))), Err(FileError::NotFound)));

        // A picked source that is replaced after it was read is refused before any copy is staged.
        let picked = form_copy::replacement_form(open(), "DEPT", "${department}", &values).unwrap();
        let retired = scratch.path().join(format!("retired.{extension}"));
        fs::rename(&source, &retired).unwrap();
        fs::copy(&retired, &source).unwrap();
        assert_eq!(picked.verify_source(), Err(FileError::ExternalChange));
    }
}

#[test]
fn r11_macro_library_drafts_are_reviewed_through_the_drafts_boundary() {
    let mut values = BTreeMap::from([
        ("title".to_owned(), "제목".to_owned()),
        ("recipient".to_owned(), "수신처".to_owned()),
        ("request".to_owned(), "검토 요청".to_owned()),
        ("enclosure".to_owned(), "점검표".to_owned()),
    ]);
    let review = drafts::review(drafts::BasicDraft::OfficialLetter, &values).unwrap();
    let expected = format!(
        "{}\n공문 · 제목: 제목 / 수신: 수신처 / 요청: 검토 요청 / 붙임: 점검표", drafts::BasicDraft::NOTICE,
    );
    assert_eq!(review.text(), expected);

    let scratch = tempfile::tempdir().unwrap();
    let target = scratch.path().join("draft.hwpx");
    let mut approved = review.approve();
    assert_eq!(approved.save_new_file(target.clone()).unwrap().format, DocumentFormat::Hwpx);
    let mut reopened = crate::open();
    let version = reopened.open_file(target).unwrap();
    let saved = [0, 1].map(|index| reopened.paragraph(version, Paragraph { section: 0, index }).unwrap().to_owned());
    assert_eq!(saved.join("\n"), expected);

    values.remove("request");
    assert_eq!(
        drafts::review(drafts::BasicDraft::OfficialLetter, &values).err(),
        Some(crate::macro_replay::ReplayError::InvalidVariable("request".to_owned())),
    );
    let plan = BTreeMap::from([
        ("title".to_owned(), "계획".to_owned()), ("purpose".to_owned(), "목적".to_owned()),
        ("schedule".to_owned(), "12월".to_owned()),
    ]);
    assert!(drafts::review(drafts::BasicDraft::Plan, &plan).unwrap().text().ends_with("계획 · 제목: 계획 / 목적: 목적 / 일정: 12월"));
}

struct LinkedDefinitions {
    _scratch: tempfile::TempDir,
    workspace: WorkspaceId,
    definitions: std::path::PathBuf,
    macros: MacroStore,
    store: BusinessTemplateStore,
    forms: std::path::PathBuf,
}

impl LinkedDefinitions {
    fn new() -> Self {
        let scratch = tempfile::tempdir().unwrap();
        let definitions = scratch.path().join("definitions");
        let templates = scratch.path().join("templates");
        let forms = scratch.path().join("forms");
        for directory in [&definitions, &templates, &forms] {
            fs::create_dir(directory).unwrap();
        }
        let workspace = new_workspace(scratch.path(), "합성 업무");
        let macros = MacroStore::open(&definitions).unwrap();
        let store = BusinessTemplateStore::open(&templates).unwrap();
        Self { _scratch: scratch, workspace, definitions, macros, store, forms }
    }

    fn snapshot(&self) -> std::path::PathBuf {
        self.definitions.join(format!("macro-definitions-{}.json", self.workspace.get()))
    }

    fn link(&self, name: &str, extension: &str, rows: &[&str]) -> std::path::PathBuf {
        let path = self.forms.join(format!("{name}.{extension}"));
        write_form(&path, rows);
        let definition = self.macros.save(self.workspace, name, "DEPT", "${department}").unwrap();
        let (form, binding) = form_link::inspect_candidate(path.clone()).unwrap();
        self.macros.set_local_template(self.workspace, &definition, Some((&form, &binding))).unwrap();
        path
    }

    fn linked(&self, name: &str) -> Option<crate::business_form::LocalBusinessFormBinding> {
        self.macros.list(self.workspace).unwrap().into_iter()
            .find(|definition| definition.name() == name)
            .and_then(|definition| definition.local_template().cloned())
    }
}

#[test]
fn r11_macro_definition_forms_merge_into_templates_without_writing_definitions() {
    for (_, extension) in FORMATS {
        let setup = LinkedDefinitions::new();
        let workspace = setup.workspace;
        setup.link("가 공문", extension, &["{{기관명}} 안내", "담당 {{담당자}}"]);
        setup.link("나 치환", extension, &["부서: DEPT"]);
        let replaced = setup.link("다 교체", extension, &["{{기관명}}"]);
        setup.link("라 중복", extension, &["{{기관명}} 알림"]);
        setup.macros.save(workspace, "마 연결 없음", "원문", "유지").unwrap();
        let other = setup.forms.join(format!("other.{extension}"));
        write_form(&other, &["다른 {{기관명}}"]);
        setup.store.register(workspace, &TemplateLabel {
            name: "라 중복".to_owned(), agency: String::new(), kind: BusinessTemplateKind::Other,
        }, &InspectedForm::open(other).unwrap()).unwrap();
        let retired = setup.forms.join(format!("retired.{extension}"));
        fs::rename(&replaced, &retired).unwrap();
        fs::copy(&retired, &replaced).unwrap();
        let definitions = fs::read(setup.snapshot()).unwrap();
        let links: Vec<_> = ["가 공문", "나 치환", "다 교체", "라 중복"].map(|name| setup.linked(name)).into();

        let import = MacroFormImport::preview(&setup.store, &setup.macros, workspace).unwrap();
        let rows: Vec<_> = import.rows().iter().map(|row| (row.name.as_str(), row.outcome.clone())).collect();
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[0], ("가 공문", MacroFormOutcome::Ready { fields: 2 }));
        assert!(matches!(&rows[1], ("나 치환", MacroFormOutcome::NoFields(_))));
        assert_eq!(rows[2], ("다 교체", MacroFormOutcome::ChangedForm));
        assert_eq!(rows[3], ("라 중복", MacroFormOutcome::NameInUse));
        assert_eq!(import.ready(), 1);
        assert_eq!(fs::read(setup.snapshot()).unwrap(), definitions);

        let imported = setup.store.merge_macro_forms(&setup.macros, &import).unwrap();
        assert_eq!(imported.len(), 1);
        assert_eq!((imported[0].name(), imported[0].agency(), imported[0].kind()), ("가 공문", "", BusinessTemplateKind::Other));
        assert_eq!(Some(imported[0].form()), links[0].as_ref());
        assert_eq!(imported[0].fields().iter().map(TemplateField::name).collect::<Vec<_>>(), ["기관명", "담당자"]);
        assert!(imported[0].open_form().is_ok());
        assert_eq!(fs::read(setup.snapshot()).unwrap(), definitions);
        let after: Vec<_> = ["가 공문", "나 치환", "다 교체", "라 중복"].map(|name| setup.linked(name)).into();
        assert_eq!(after, links);

        // Running the import again adds nothing.
        let again = MacroFormImport::preview(&setup.store, &setup.macros, workspace).unwrap();
        assert_eq!(again.rows()[0].outcome, MacroFormOutcome::AlreadyListed);
        assert_eq!(again.ready(), 0);
        assert!(setup.store.merge_macro_forms(&setup.macros, &again).unwrap().is_empty());
        assert_eq!(setup.store.list(workspace).unwrap().len(), 2);

        // An import reviewed before the definitions changed is refused as a whole.
        // Putting the original file back restores the reviewed link.
        fs::remove_file(&replaced).unwrap();
        fs::rename(&retired, &replaced).unwrap();
        let reviewed = MacroFormImport::preview(&setup.store, &setup.macros, workspace).unwrap();
        assert_eq!(reviewed.rows()[2].outcome, MacroFormOutcome::Ready { fields: 1 });
        setup.macros.save(workspace, "바 새 정의", "원문", "유지").unwrap();
        assert!(matches!(
            setup.store.merge_macro_forms(&setup.macros, &reviewed), Err(BusinessTemplateError::ChangedMacroDefinitions)
        ));
        assert_eq!(setup.store.list(workspace).unwrap().len(), 2);
    }
}

#[test]
fn r11_macro_definition_forms_move_after_keeping_a_copy_of_the_definition_file() {
    for (_, extension) in FORMATS {
        let setup = LinkedDefinitions::new();
        let workspace = setup.workspace;
        setup.link("가 공문", extension, &["{{기관명}} 안내", "담당 {{담당자}}"]);
        setup.link("나 치환", extension, &["부서: DEPT"]);
        let moved_link = setup.linked("가 공문").unwrap();
        let kept_link = setup.linked("나 치환");
        let definitions = fs::read(setup.snapshot()).unwrap();

        let import = MacroFormImport::preview(&setup.store, &setup.macros, workspace).unwrap();
        let moved = setup.store.move_macro_forms(&setup.macros, &setup.definitions, &import).unwrap();
        assert_eq!(moved.imported.len(), 1);
        assert_eq!(moved.imported[0].form(), &moved_link);
        assert_eq!(moved.detached, ["가 공문"]);
        assert!(moved.kept.is_empty());
        let backup = moved.backup.unwrap();
        assert!(backup.file_name().unwrap().to_string_lossy()
            .ends_with(&format!("{}.macro-definitions-backup-1.json", workspace.get())));
        assert_eq!(fs::read(&backup).unwrap(), definitions);
        assert_eq!(setup.linked("가 공문"), None);
        assert_eq!(setup.linked("나 치환"), kept_link);
        assert!(setup.store.list(workspace).unwrap()[0].open_form().is_ok());

        // The released definition no longer offers a form, so nothing is moved or copied again.
        let again = MacroFormImport::preview(&setup.store, &setup.macros, workspace).unwrap();
        assert_eq!(again.ready(), 0);
        assert!(setup.store.move_macro_forms(&setup.macros, &setup.definitions, &again).unwrap().backup.is_none());

        // A plan reviewed before the definitions changed writes no copy and releases nothing.
        setup.link("다 새 공문", extension, &["{{제목}}"]);
        let reviewed = MacroFormImport::preview(&setup.store, &setup.macros, workspace).unwrap();
        assert_eq!(reviewed.ready(), 1);
        setup.macros.save(workspace, "라 새 정의", "원문", "유지").unwrap();
        assert!(matches!(
            setup.store.move_macro_forms(&setup.macros, &setup.definitions, &reviewed),
            Err(BusinessTemplateError::ChangedMacroDefinitions)
        ));
        assert!(setup.linked("다 새 공문").is_some());
        let backups = fs::read_dir(setup.store.directory()).unwrap()
            .filter(|entry| entry.as_ref().unwrap().file_name().to_string_lossy().contains("macro-definitions-backup")).count();
        assert_eq!(backups, 1);
    }
}

/// A registered practice letter with saved agency facts in a fresh workspace.
fn registered_letter(scratch: &Path, extension: &str) -> (BusinessTemplate, std::path::PathBuf, Vec<u8>) {
    let profile = scratch.join("templates");
    fs::create_dir(&profile).unwrap();
    let workspace = new_workspace(scratch, "합성 업무");
    let source = scratch.join(format!("letter.{extension}"));
    save_synthetic_official_letter(source.clone()).unwrap();
    let original = fs::read(&source).unwrap();
    let store = BusinessTemplateStore::open(&profile).unwrap();
    let registered = store.register(workspace, &label("연습 공문"), &InspectedForm::open(source.clone()).unwrap()).unwrap();
    (store.save_defaults(&registered, &agency_facts()).unwrap(), source, original)
}

#[test]
fn n040_approval_block_table_form_fills_and_saves_in_both_formats() {
    use crate::{CellParagraph, CellTextRange, ReplaceCellText};
    const TITLE: &str = "결재 문서: {{제목}}";
    let approval = [("기안", "{{기안자}}"), ("검토", "{{검토자}}"), ("결재", "{{결재권자}}")];
    for (format, extension) in FORMATS {
        let scratch = tempfile::tempdir().unwrap();
        let profile = scratch.path().join("templates");
        fs::create_dir(&profile).unwrap();
        let workspace = new_workspace(scratch.path(), "합성 업무");
        // A practice approval block: a title line and a 2×3 table with role names over signer fields.
        let mut editor = crate::open();
        let blank = editor.create_document().unwrap();
        let body = Paragraph { section: 0, index: 0 };
        let titled = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: body, bytes: 0..0 }, replacement: TITLE,
        }).unwrap();
        let mut version = editor.insert_table(titled, TextPosition { paragraph: body, byte: TITLE.len() }, 2, 3).unwrap();
        let table = [0, 1].into_iter()
            .find_map(|index| editor.tables(version, Paragraph { section: 0, index }).ok()?.first().copied())
            .unwrap();
        for (column, (role, field)) in approval.iter().enumerate() {
            for (row, text) in [(0, *role), (1, *field)] {
                let paragraph = CellParagraph { table, row, column: column as u16, paragraph: 0 };
                version = editor.replace_cell_text(ReplaceCellText {
                    version, range: CellTextRange { paragraph, bytes: 0..0 }, replacement: text,
                }).unwrap().version;
            }
        }
        let source = scratch.path().join(format!("approval.{extension}"));
        editor.save_new_file(version, source.clone()).unwrap();
        let original = fs::read(&source).unwrap();

        let store = BusinessTemplateStore::open(&profile).unwrap();
        let inspected = InspectedForm::open(source.clone()).unwrap();
        assert_eq!(inspected.fields().iter().map(TemplateField::name).collect::<Vec<_>>(), ["검토자", "결재권자", "기안자", "제목"]);
        let template = store.register(workspace, &label("결재 양식"), &inspected).unwrap();
        let signers = BTreeMap::from([
            ("검토자".to_owned(), "합성 팀장".to_owned()), ("결재권자".to_owned(), "합성 부서장".to_owned()),
        ]);
        let template = store.save_defaults(&template, &signers).unwrap();

        let form = template.open_form().unwrap();
        let lines = template.fill_lines(&form);
        assert!(lines.contains("검토자=합성 팀장") && lines.contains("결재권자=합성 부서장") && lines.contains("기안자="));
        let mut values = signers.clone();
        values.insert("기안자".to_owned(), "담당자 갑".to_owned());
        values.insert("제목".to_owned(), "연습 결재".to_owned());
        let review = form.preview(&values).unwrap();
        let (before, after) = review.text();
        let sheet = TemplateReviewSheet::build(&template, format, &values, before, after);
        assert!(sheet.blocking().is_empty(), "{:?}", sheet.blocking());
        for expected in ["결재 문서: 연습 결재", "표 1행 1열 · 기안", "표 2행 1열 · 담당자 갑", "표 2행 2열 · 합성 팀장", "표 2행 3열 · 합성 부서장"] {
            assert!(after.contains(expected), "{expected} in {after}");
        }
        assert!(sheet.rows().iter().any(|row| row.name == "결재권자" && row.source == TemplateFieldSource::SavedDefault));

        let target = scratch.path().join(format!("approved.{extension}"));
        assert_eq!(review.approve().save_new_file(target.clone()).unwrap().format, format);
        let mut reader = crate::open();
        let saved = reader.open_file(target).unwrap();
        assert_eq!(reader.paragraph(saved, body).unwrap(), "결재 문서: 연습 결재");
        assert_eq!(reader.tables(saved, table.anchor).unwrap(), [table]);
        for (column, (role, signer)) in [("기안", "담당자 갑"), ("검토", "합성 팀장"), ("결재", "합성 부서장")].into_iter().enumerate() {
            let cell = |row| CellParagraph { table, row, column: column as u16, paragraph: 0 };
            assert_eq!(reader.cell_paragraph(saved, cell(0)).unwrap(), role);
            assert_eq!(reader.cell_paragraph(saved, cell(1)).unwrap(), signer);
        }
        assert_eq!(fs::read(&source).unwrap(), original);
    }
}

#[test]
fn n040_narrative_suggestion_request_carries_only_blank_names_and_the_memo() {
    use crate::business_form::BodyFormSuggestions;
    const MEMO: &str = "합성 메모: 검토 자료 준비 완료";
    const SUGGESTION: &str = "준비한 합성 자료를 검토해 주시기 바랍니다.";
    for (format, extension) in FORMATS {
        let scratch = tempfile::tempdir().unwrap();
        let (template, source, original) = registered_letter(scratch.path(), extension);
        let form = template.open_form().unwrap();
        let lines = |values: &BTreeMap<String, String>| {
            values.iter().map(|(name, value)| format!("{name}={value}")).collect::<Vec<_>>().join("\r\n")
        };
        let mut manual = letter_values();
        manual.insert("요청 내용".to_owned(), String::new());
        // A filled narrative field, or a blank plain field, is not a suggestion request.
        assert!(form.parse_suggestion_input(&lines(&letter_values())).is_err());
        let mut blank_plain = manual.clone();
        blank_plain.insert("제목".to_owned(), String::new());
        assert!(form.parse_suggestion_input(&lines(&blank_plain)).is_err());

        let input = form.parse_suggestion_input(&lines(&manual)).unwrap();
        assert_eq!(input.names(), ["요청 내용"]);
        for memo in ["", "  ", "줄\n바꿈", &"메".repeat(801)] {
            assert!(input.prompt(memo).is_err(), "{memo:?}");
        }
        let prompt = input.prompt(MEMO).unwrap();
        let (_, payload) = prompt.split_once("\n\n").unwrap();
        let sent: serde_json::Value = serde_json::from_str(payload).unwrap();
        assert_eq!(sent, json!({"names": ["요청 내용"], "memo": MEMO}));
        // No manual value, agency fact or form text leaves the computer.
        for kept in manual.values().filter(|value| !value.is_empty()).map(String::as_str)
            .chain(["{{", "발신:", SYNTHETIC_FORM_NOTICE, "연습 공문"])
        {
            assert!(!prompt.contains(kept), "{kept} must stay local");
        }

        let names = input.names().to_vec();
        let reply = |fields: serde_json::Value| json!({"fields": fields}).to_string();
        for rejected in [
            reply(json!([])),
            reply(json!([{"name": "요청 내용", "value": SUGGESTION}, {"name": "요청 내용", "value": "둘째"}])),
            reply(json!([{"name": "제목", "value": "덮어쓰기"}])),
            reply(json!([{"name": "요청 내용", "value": format!(" {SUGGESTION}")}])),
            reply(json!([{"name": "요청 내용", "value": "{{요청 내용}}"}])),
            reply(json!([{"name": "요청 내용", "value": "숨은\u{202e}문자"}])),
            json!({"fields": [{"name": "요청 내용", "value": SUGGESTION}], "extra": true}).to_string(),
        ] {
            assert!(BodyFormSuggestions::parse(&names, &rejected).is_err(), "{rejected}");
        }
        let suggestions = BodyFormSuggestions::parse(&names, &reply(json!([{"name": "요청 내용", "value": SUGGESTION}]))).unwrap();
        let merged = input.merge(suggestions).unwrap();
        let mut expected_values = letter_values();
        expected_values.insert("요청 내용".to_owned(), SUGGESTION.to_owned());
        assert_eq!(merged, expected_values);

        let review = form.preview(&merged).unwrap();
        let mut expected = FILLED_LETTER.map(str::to_owned);
        expected[4] = SUGGESTION.to_owned();
        assert_eq!(review.text().1, expected.join("\r\n"));
        let target = scratch.path().join(format!("suggested.{extension}"));
        assert_eq!(review.approve().save_new_file(target.clone()).unwrap().format, format);
        let mut reader = crate::open();
        let saved = reader.open_file(target).unwrap();
        assert_eq!(reader.paragraph(saved, Paragraph { section: 0, index: 4 }).unwrap(), SUGGESTION);
        assert_eq!(fs::read(&source).unwrap(), original);
    }
}

#[test]
fn n040_filled_form_and_attachments_travel_in_a_verified_review_bundle_and_archive() {
    use crate::business_review_bundle::{BusinessReviewDocument, ReviewArchiveOutcome, VerifiedBusinessReviewBundle};
    const MEMO: &str = "합성 검토 메모";
    for (format, extension) in FORMATS {
        let scratch = tempfile::tempdir().unwrap();
        let (template, source, original) = registered_letter(scratch.path(), extension);
        let filled = scratch.path().join(format!("filled.{extension}"));
        template.open_form().unwrap().preview(&letter_values()).unwrap().approve().save_new_file(filled.clone()).unwrap();
        let filled_bytes = fs::read(&filled).unwrap();
        let note = scratch.path().join("검토 의견.txt");
        fs::write(&note, "합성 의견").unwrap();

        let mut editor = crate::open();
        let opened = editor.open_file(filled.clone()).unwrap();
        let verified = editor.verified_view_source(opened).unwrap();
        let document = BusinessReviewDocument::capture(&verified).unwrap();
        let attachments = document.capture_attachments(vec![source.clone(), note.clone()]).unwrap();
        let bundle = document.review(attachments, MEMO).unwrap();
        assert_eq!(bundle.attachment_paths().count(), 2);
        let zip = scratch.path().join("review.zip");
        bundle.approve().save_new_zip(&zip).unwrap();
        let zip_bytes = fs::read(&zip).unwrap();

        let opened_bundle = || VerifiedBusinessReviewBundle::open(zip.clone()).unwrap();
        let listed = opened_bundle();
        assert_eq!(listed.memo(), MEMO);
        assert_eq!(listed.document_name(), format!("filled.{extension}"));
        assert_eq!(listed.attachment_names().collect::<Vec<_>>(), [format!("letter.{extension}").as_str(), "검토 의견.txt"]);
        assert_eq!(listed.attachment_documents().map(|(index, _)| index).collect::<Vec<_>>(), [0]);
        let read_rows = |bytes: &[u8], opened_format: DocumentFormat, rows: usize| {
            assert_eq!(opened_format, format);
            let mut reader = crate::open();
            let version = reader.open_document(bytes).unwrap();
            (0..rows).map(|index| reader.paragraph(version, Paragraph { section: 0, index }).unwrap().to_owned()).collect::<Vec<_>>()
        };
        assert_eq!(listed.open_body(|bytes, opened_format| read_rows(bytes, opened_format, 9)).unwrap(), FILLED_LETTER);
        let attachment = opened_bundle().open_attachment(0, |bytes, opened_format| read_rows(bytes, opened_format, 9)).unwrap();
        assert_eq!(attachment, SYNTHETIC_OFFICIAL_LETTER_ROWS);
        assert!(opened_bundle().open_attachment(1, |_, _| ()).is_err());

        // Archiving stores the exact bundle once under its digest and recognises the same file again.
        let folder = scratch.path().join("archive");
        fs::create_dir(&folder).unwrap();
        let archive = opened_bundle().prepare_archive(&folder).unwrap();
        let target = archive.target_path().to_owned();
        assert_eq!(archive.approve().store().unwrap(), ReviewArchiveOutcome::Created);
        assert_eq!(opened_bundle().prepare_archive(&folder).unwrap().approve().store().unwrap(), ReviewArchiveOutcome::Existing);
        assert_eq!(fs::read(&target).unwrap(), zip_bytes);
        assert!(VerifiedBusinessReviewBundle::open(target).is_ok());
        for (path, bytes) in [(&zip, &zip_bytes), (&filled, &filled_bytes), (&source, &original)] {
            assert_eq!(&fs::read(path).unwrap(), bytes);
        }
    }
}

#[test]
fn n040_template_kinds_are_read_only_from_their_exact_labels() {
    for kind in BusinessTemplateKind::ALL {
        assert_eq!(BusinessTemplateKind::parse_label(&format!(" {} ", kind.label())), Some(kind));
    }
    assert_eq!(BusinessTemplateKind::parse_label("공문서"), None);
    assert_eq!(BusinessTemplateKind::parse_label(""), None);
}
