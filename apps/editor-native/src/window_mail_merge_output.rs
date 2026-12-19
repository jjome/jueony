//! 메일 머지 만들기 (Alt+M): reads the chosen data, lets the user pick its records (주소록 레코드
//! 선택) and connect fields it does not name (필드 이름 연결), merges it into the document and
//! sends the result where 출력 방향 says: 프린터 (인쇄 설정's choice or Jueony's 인쇄 dialog, then
//! the print queue), 화면 (a new document tab), 파일 (a new HWPX file) or 메일 (one message per
//! record).

use super::*;

use crate::mail_merge_data::Record;
use crate::mail_merge_dialog::{MergeOutput, MergeSource, PrintSetup};
use crate::mail_merge_mail::{MailError, MailPlan, OutgoingMail};

/// The records `source` holds, or the notice to show.
fn read_records(preview: &RefCell<Preview>, source: &MergeSource) -> std::result::Result<Vec<Record>, &'static str> {
    const UNREADABLE: &str = "자료 파일을 읽을 수 없습니다.";
    const NO_RECORDS: &str = "자료 파일에서 필드 이름과 레코드를 읽지 못했습니다.";
    let text = |bytes: &[u8]| crate::text_import::decode(bytes, 0).map(|(text, _)| text);
    match source {
        MergeSource::AddressBook => {
            let records = crate::mail_merge_contacts::contacts_folder().map(|folder| crate::mail_merge_contacts::read_folder(&folder)).unwrap_or_default();
            if records.is_empty() { Err("주소록에 연락처가 없습니다.") } else { Ok(records) }
        }
        MergeSource::Outlook => {
            let records = crate::mail_merge_outlook::read_contacts().map_err(|_| "Outlook 연락처를 읽지 못했습니다. Outlook이 설정되어 있는지 확인하세요.")?;
            if records.is_empty() { Err("Outlook 연락처에 레코드가 없습니다.") } else { Ok(records) }
        }
        MergeSource::Hangul(path) => {
            let bytes = std::fs::read(path).map_err(|_| UNREADABLE)?;
            let extension = path.extension().and_then(|extension| extension.to_str()).unwrap_or_default().to_ascii_lowercase();
            let records = if extension == "hwp" || extension == "hwpx" {
                preview.borrow_mut().document_lines(&bytes).ok().and_then(|lines| crate::mail_merge_data::from_lines(&lines))
            } else {
                text(&bytes).and_then(|text| crate::mail_merge_data::from_text(&text))
            };
            records.ok_or(NO_RECORDS)
        }
        MergeSource::Sheet(path) => {
            let bytes = std::fs::read(path).map_err(|_| UNREADABLE)?;
            text(&bytes).and_then(|text| crate::mail_merge_data::from_csv(&text)).ok_or(NO_RECORDS)
        }
        MergeSource::Dbf { path, code } => {
            let bytes = std::fs::read(path).map_err(|_| UNREADABLE)?;
            crate::mail_merge_dbf::read(&bytes, *code).map_err(crate::mail_merge_dbf::DbfError::message)
        }
    }
}

/// 주소록 레코드 선택 (주소록, 한셀/엑셀 and DBF data, as in Hangul) and, when the document has
/// fields the data does not name, 필드 이름 연결: the records to merge, each with the document's
/// fields filled from their data fields, or `None` when either dialog was cancelled.
fn pick_records(hwnd: HWND, source: &MergeSource, records: Vec<Record>, fields: &[String]) -> Option<Vec<Record>> {
    use crate::mail_merge_records as picked;
    let data = picked::data_fields(&records);
    let records = if picked::asks_for_records(source) {
        let rows = records.iter().map(|record| picked::record_row(record, &data)).collect();
        let chosen = crate::mail_merge_pick_dialog::choose_records(hwnd, data.clone(), rows)?;
        picked::chosen_records(&records, &chosen)
    } else {
        records
    };
    if records.is_empty() {
        return None;
    }
    let missing = picked::unmatched_fields(fields, &data);
    let links = if missing.is_empty() { Vec::new() } else { crate::mail_merge_pick_dialog::link_fields(hwnd, missing, data)? };
    Some(picked::linked_records(&records, fields, &links))
}

/// A merged document opened for printing, and its page count.
pub(super) struct MergedPrint {
    pub(super) preview: Preview,
    pub(super) pages: u32,
}

/// 프린터: the merged HWPX opened apart from the document tabs, ready for the print job.
pub(super) fn merged_print_source(merged: &[u8]) -> std::result::Result<MergedPrint, DocumentError> {
    let preview = Preview::new_reviewed_document_copy(merged, jueony_editor_native::DocumentFormat::Hwpx)?;
    let pages = preview.page_count()?;
    if pages == 0 {
        return Err(DocumentError::Unsupported);
    }
    Ok(MergedPrint { preview, pages })
}

/// 메일: one record's message. 첨부 파일로 writes the merged copy into `folder`; 본문으로 sends
/// its paragraphs, one line each.
pub(super) fn outgoing_mail(
    plan: &MailPlan, index: usize, address: &str, merged: &[u8], lines: &[String], folder: Option<&Path>,
) -> std::io::Result<OutgoingMail> {
    let (body, attachment) = match folder.filter(|_| plan.attach) {
        Some(folder) => (String::new(), Some(crate::mail_merge_mail::write_attachment(folder, index, &plan.subject, merged)?)),
        None => (lines.join("\r\n"), None),
    };
    Ok(OutgoingMail { to: address.to_owned(), subject: plan.subject.clone(), body, attachment })
}

impl WindowState {
    /// Hangul's 메일 머지 만들기 (Alt+M).
    pub(super) fn make_mail_merge(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        if self.preview.borrow().mail_merge_fields().is_empty() {
            return self.set_notice(hwnd, "문서에 메일 머지 필드가 없습니다. 메일 머지 필드 넣기(Ctrl+K,M)로 먼저 넣으세요.");
        }
        let pages = self.preview.borrow().page_count().unwrap_or(1);
        self.file_prompt.set(true);
        let chosen = crate::mail_merge_dialog::make(hwnd, pages);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some(choice) = chosen else { return };
        let records = match read_records(&self.preview, &choice.source) {
            Ok(records) => records,
            Err(notice) => return self.set_notice(hwnd, notice),
        };
        let fields = self.preview.borrow().mail_merge_fields();
        self.file_prompt.set(true);
        let records = pick_records(hwnd, &choice.source, records, &fields);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some(records) = records else { return };
        if let MergeOutput::Mail(plan) = &choice.output {
            return self.mail_mail_merge(hwnd, &records, plan);
        }
        let merged = self.preview.borrow().mail_merge(&records, choice.continue_pages);
        let Ok(merged) = merged else {
            return self.set_notice(hwnd, "이 문서로는 메일 머지를 만들 수 없습니다.");
        };
        match &choice.output {
            MergeOutput::File(path) => {
                if path.exists() {
                    return self.set_notice(hwnd, "같은 이름의 파일이 있습니다. 새 파일 이름을 고르세요.");
                }
                match std::fs::write(path, &merged) {
                    Ok(()) => self.set_notice(hwnd, &format!("메일 머지 결과 {}건을 저장했습니다.", records.len())),
                    Err(_) => self.set_notice(hwnd, "메일 머지 결과를 저장하지 못했습니다."),
                }
            }
            MergeOutput::Printer => self.print_mail_merge(hwnd, &merged, choice.print_setup.as_ref()),
            MergeOutput::Screen | MergeOutput::Mail(_) => {
                if self.open_merged_document(hwnd, &merged) {
                    self.set_notice(hwnd, &format!("메일 머지 결과 {}건을 새 문서로 열었습니다.", records.len()));
                }
            }
        }
    }

    /// 출력 방향 › 프린터: the merged pages printed as 인쇄 설정 chose or, without it, as Jueony's
    /// 인쇄 dialog on the merged document chooses; then the print queue.
    fn print_mail_merge(&self, hwnd: HWND, merged: &[u8], setup: Option<&PrintSetup>) {
        if self.print_job.borrow().is_some() {
            return self.set_notice(hwnd, "다른 인쇄 작업이 끝난 뒤 다시 만드세요.");
        }
        let Ok(MergedPrint { preview, pages }) = merged_print_source(merged) else {
            return self.set_notice(hwnd, "메일 머지 결과를 인쇄할 쪽으로 만들 수 없습니다.");
        };
        let job = match setup {
            Some(setup) => setup.for_merged(pages),
            None => {
                crate::hangul_print_dialog::offer_printed_numbers(preview.printed_page_numbers().ok());
                crate::hangul_print_dialog::offer_selected_pages(None);
                crate::hangul_print_dialog::offer_linked_documents(0);
                self.file_prompt.set(true);
                let chosen = crate::hangul_print_dialog::hangul_print(hwnd, pages, 0, None);
                self.file_prompt.set(false);
                match chosen {
                    // 미리 보기 shows the merged pages, as Hangul's 화면 does.
                    Ok(Some(crate::hangul_print_dialog::PrintChoice::Preview)) => {
                        let _ = self.open_merged_document(hwnd, merged);
                        return;
                    }
                    Ok(Some(choice)) => match PrintSetup::from_choice(choice) {
                        Some(job) => job,
                        None => return,
                    },
                    Ok(None) => return,
                    Err(error) => return show_file_error(hwnd, &format!("인쇄 설정을 열 수 없습니다. {error:?}")),
                }
            }
        };
        let PrintSetup { settings, order, mode, mut extras, to_file, scale } = job;
        let output = if to_file {
            match file_dialog::save_print_file(hwnd) {
                Ok(Some(path)) => Some(path),
                Ok(None) => return,
                Err(error) => return show_file_error(hwnd, &error.to_string()),
            }
        } else {
            None
        };
        if self.print_job.borrow().is_some() {
            return self.set_notice(hwnd, "인쇄 설정 중 다른 인쇄 작업이 시작됐습니다.");
        }
        let pdf = match preview.print_pdf(settings.pages(), extras.omit) {
            Ok(bytes) => bytes,
            Err(error) => return show_file_error(hwnd, &format!("인쇄할 쪽을 만들 수 없습니다. {error:?}")),
        };
        // As 인쇄 does: the watermark goes into the pages, on 종이 or 쪽 기준 of the merged document.
        let pdf = match crate::print_watermark::setting(&extras) {
            Some(mark) => {
                let areas = preview.page_body_areas();
                let span = settings.pages();
                let body = areas.get(span.start as usize..span.end as usize).unwrap_or(&[]);
                match crate::print_watermark::bake(pdf, &mark, body) {
                    Ok(pdf) => pdf,
                    Err(error) => return show_file_error(hwnd, &error),
                }
            }
            None => pdf,
        };
        extras.watermark = None;
        extras.page_total = pages;
        extras.document_name = "메일 머지".to_owned();
        extras.date = super::window_calendar_stamp::today_iso();
        extras.linked = false;
        if extras.skip_blank {
            extras.blank_pages = preview.blank_pages(settings.pages());
        }
        if extras.field_guides || extras.memos || extras.proofs {
            extras.marks = preview.print_marks(extras.field_guides, extras.memos, extras.proofs);
        }
        self.queue_print(hwnd, || start_print_with_options(pdf, settings, "Jueony 메일 머지".into(), mode, order, scale, extras, output));
    }

    /// 출력 방향 › 메일: one message per record that has an address in 주소 필드, after the user
    /// agrees to send them.
    fn mail_mail_merge(&self, hwnd: HWND, records: &[Record], plan: &MailPlan) {
        let (targets, missing) = crate::mail_merge_mail::addressed(records, &plan.address_field);
        if targets.is_empty() {
            return self.set_notice(hwnd, &format!("주소 필드 '{}'에 전자 우편 주소가 있는 레코드가 없습니다.", plan.address_field));
        }
        let skipped = if missing > 0 { format!("\n주소가 없는 레코드 {missing}건은 건너뜁니다.") } else { String::new() };
        let question: Vec<u16> = format!("기본 메일 프로그램으로 메일 {}통을 보냅니다.{skipped}\n계속할까요?", targets.len()).encode_utf16().chain([0]).collect();
        let title: Vec<u16> = "메일 머지 만들기".encode_utf16().chain([0]).collect();
        let answer = unsafe {
            windows::Win32::UI::WindowsAndMessaging::MessageBoxW(
                Some(hwnd), PCWSTR(question.as_ptr()), PCWSTR(title.as_ptr()),
                windows::Win32::UI::WindowsAndMessaging::MB_OKCANCEL | windows::Win32::UI::WindowsAndMessaging::MB_ICONQUESTION,
            )
        };
        if answer != windows::Win32::UI::WindowsAndMessaging::IDOK {
            return;
        }
        let folder = if plan.attach {
            match crate::mail_merge_mail::attachment_folder() {
                Ok(folder) => Some(folder),
                Err(_) => return self.set_notice(hwnd, "첨부 파일을 만들 폴더를 준비하지 못했습니다."),
            }
        } else {
            None
        };
        let mut sent = 0;
        for (index, address) in &targets {
            let merged = self.preview.borrow().mail_merge(std::slice::from_ref(&records[*index]), true);
            let Ok(merged) = merged else {
                return self.set_notice(hwnd, "이 문서로는 메일 머지를 만들 수 없습니다.");
            };
            let lines = if plan.attach { Vec::new() } else { self.preview.borrow_mut().document_lines(&merged).unwrap_or_default() };
            let Ok(mail) = outgoing_mail(plan, *index, address, &merged, &lines, folder.as_ref().map(|folder| folder.path())) else {
                return self.set_notice(hwnd, "첨부 파일을 쓰지 못했습니다.");
            };
            match crate::mail_merge_mail::send(hwnd, &mail) {
                Ok(()) => sent += 1,
                Err(MailError::Cancelled) => break,
                Err(MailError::Unavailable) => return self.set_notice(hwnd, "기본 메일 프로그램을 찾지 못해 메일을 보낼 수 없습니다."),
                Err(MailError::Failed(code)) => {
                    return self.set_notice(hwnd, &format!("{address}에게 보내지 못했습니다(MAPI 오류 {code}). 보낸 메일: {sent}통"));
                }
            }
        }
        self.set_notice(hwnd, &format!("메일 머지 메일 {sent}통을 보냈습니다."));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "{{이름}}님께": the field first, then the text after the caret it leaves.
    fn letter() -> Preview {
        let mut preview = Preview::new().unwrap();
        preview.insert_mail_merge_field("이름").unwrap();
        for ch in "님께".chars() {
            assert!(preview.insert_character(ch));
        }
        preview
    }

    fn merged_letters(continue_pages: bool) -> (Vec<u8>, Vec<Record>) {
        let preview = letter();
        let records: Vec<Record> = [("김철수", "kim@example.com"), ("이영희", ""), ("박민수", "park@example.com")].iter()
            .map(|(name, mail)| vec![("이름".to_owned(), (*name).to_owned()), ("메일".to_owned(), (*mail).to_owned())])
            .collect();
        (preview.mail_merge(&records, continue_pages).unwrap(), records)
    }

    #[test]
    fn the_printer_gets_one_page_per_record_and_page_numbers_follow_the_check() {
        let (merged, records) = merged_letters(true);
        let source = merged_print_source(&merged).unwrap();
        assert_eq!(source.pages as usize, records.len());
        assert_eq!(source.preview.printed_page_numbers().unwrap(), vec![1, 2, 3], "쪽 번호 잇기");
        // The print job's pages: what the print queue receives.
        let pdf = source.preview.print_pdf(0..source.pages, 0).unwrap();
        assert!(pdf.starts_with(b"%PDF"), "a PDF for the print workflow");
        let (restarted, _) = merged_letters(false);
        assert_eq!(merged_print_source(&restarted).unwrap().preview.printed_page_numbers().unwrap(), vec![1, 1, 1]);
        assert!(merged_print_source(b"not a document").is_err());
    }

    /// 인쇄 설정 over a one-page letter: a stand-in printer (no driver is opened or printed to).
    fn letter_setup() -> PrintSetup {
        let mode = vec![std::mem::MaybeUninit::new(0_u32); size_of::<windows::Win32::Graphics::Gdi::DEVMODEW>().div_ceil(4)];
        let settings = crate::print_dialog::printer_settings("메일 머지 시험 프린터", mode, 0..1, 1).unwrap();
        let extras = crate::print_extras::PrintExtras { page_list: Some(vec![0]), blank_pages: vec![0], toner_saving: true, ..Default::default() };
        let order = crate::print_workflow::PageOrder { reverse: true, ..Default::default() };
        let choice = crate::hangul_print_dialog::PrintChoice::Print {
            settings, order, mode: crate::n_up::NUpMode::Two, extras, to_file: true, scale: crate::print_sink::PrintScale::ActualSize,
        };
        PrintSetup::from_choice(choice).expect("인쇄 keeps its choice")
    }

    #[test]
    fn print_setup_carries_over_to_every_merged_page() {
        assert!(PrintSetup::from_choice(crate::hangul_print_dialog::PrintChoice::Preview).is_none(), "미리 보기 keeps nothing");
        let setup = letter_setup();
        assert_eq!(setup.settings.pages(), 0..1, "chosen over the letter's own page");
        let (merged, records) = merged_letters(true);
        let source = merged_print_source(&merged).unwrap();
        let job = setup.for_merged(source.pages);
        assert_eq!(job.settings.pages(), 0..records.len() as u32, "every merged page, one per record");
        assert_eq!(job.settings.device_name_for_test(), "메일 머지 시험 프린터");
        assert_eq!((job.mode, job.to_file, job.order.reverse, job.extras.toner_saving), (crate::n_up::NUpMode::Two, true, true, true));
        assert_eq!((job.extras.page_list.as_ref(), job.extras.blank_pages.len()), (None, 0), "the letter's page list does not apply");
        // The job's pages, built as far as the print queue and no further.
        let pdf = source.preview.print_pdf(job.settings.pages(), job.extras.omit).unwrap();
        assert!(pdf.starts_with(b"%PDF"));
    }

    #[test]
    fn mail_goes_as_the_body_or_as_an_attachment() {
        let (_, records) = merged_letters(true);
        let mut preview = letter();
        let (targets, missing) = crate::mail_merge_mail::addressed(&records, "메일");
        assert_eq!((targets.len(), missing), (2, 1));
        let (index, address) = &targets[1];
        let merged = preview.mail_merge(std::slice::from_ref(&records[*index]), true).unwrap();
        let lines = preview.document_lines(&merged).unwrap();
        let plan = MailPlan { subject: "초대장".into(), attach: false, address_field: "메일".into() };
        let body = outgoing_mail(&plan, *index, address, &merged, &lines, None).unwrap();
        assert_eq!((body.to.as_str(), body.subject.as_str(), body.attachment.as_ref()), ("park@example.com", "초대장", None));
        assert!(body.body.contains("박민수님께"), "{:?}", body.body);
        let folder = crate::mail_merge_mail::attachment_folder().unwrap();
        let attach = MailPlan { attach: true, ..plan };
        let attached = outgoing_mail(&attach, *index, address, &merged, &lines, Some(folder.path())).unwrap();
        let path = attached.attachment.expect("an attached copy");
        assert_eq!(path.file_name().unwrap(), "초대장.hwpx");
        assert!(attached.body.is_empty());
        let reopened = Preview::new_reviewed_document_copy(&std::fs::read(&path).unwrap(), jueony_editor_native::DocumentFormat::Hwpx).unwrap();
        assert_eq!(reopened.page_count().unwrap(), 1);
    }
}
