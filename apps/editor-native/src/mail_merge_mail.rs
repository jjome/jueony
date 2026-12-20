//! 메일 머지 만들기 › 출력 방향 › 메일: one message per record, through the default mail program's
//! Simple MAPI (MAPISendMailW), as Hangul sends it. The record's merged copy is the message body
//! (본문으로) or an attached HWPX file (첨부 파일로); 주소 필드 names the field (or its number)
//! holding the address. mapi32.dll is opened at run time, so a PC without a mail program only
//! loses this choice.

use std::path::{Path, PathBuf};

use windows::Win32::Foundation::HWND;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::core::{PCWSTR, s, w};

use crate::mail_merge_data::Record;

/// 메일's settings in 메일 머지 만들기.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MailPlan {
    pub(crate) subject: String,
    /// 첨부 파일로 (else 본문으로).
    pub(crate) attach: bool,
    pub(crate) address_field: String,
}

/// The value of 주소 필드 in `record`: a field name, or a field number from 1 as Hangul takes it.
pub(crate) fn record_address(record: &Record, field: &str) -> Option<String> {
    let field = field.trim();
    let by_name = record.iter().find(|(name, _)| name.trim() == field).map(|(_, value)| value);
    let by_number = || field.parse::<usize>().ok().and_then(|number| number.checked_sub(1)).and_then(|index| record.get(index)).map(|(_, value)| value);
    by_name.or_else(by_number).map(|value| value.trim().to_owned()).filter(|address| valid_address(address))
}

/// An Internet mail address: one `@` with text on both sides and no spaces.
pub(crate) fn valid_address(address: &str) -> bool {
    let mut parts = address.split('@');
    matches!((parts.next(), parts.next(), parts.next()), (Some(user), Some(host), None)
        if !user.is_empty() && host.contains('.') && !host.starts_with('.') && !host.ends_with('.'))
        && !address.chars().any(|ch| ch.is_whitespace() || ch.is_control() || matches!(ch, '<' | '>' | ',' | ';'))
}

/// Records that have an address (index, address), and how many have none.
pub(crate) fn addressed(records: &[Record], field: &str) -> (Vec<(usize, String)>, usize) {
    let found: Vec<(usize, String)> = records.iter().enumerate()
        .filter_map(|(index, record)| record_address(record, field).map(|address| (index, address)))
        .collect();
    let missing = records.len() - found.len();
    (found, missing)
}

/// The attached file's name: the subject, without characters Windows file names refuse.
pub(crate) fn attachment_name(subject: &str) -> String {
    let stem: String = subject.trim().chars()
        .map(|ch| if ch.is_control() || matches!(ch, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') { '_' } else { ch })
        .take(80).collect();
    let stem = stem.trim().trim_end_matches('.');
    format!("{}.hwpx", if stem.is_empty() { "메일 머지" } else { stem })
}

/// One message to send.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct OutgoingMail {
    pub(crate) to: String,
    pub(crate) subject: String,
    pub(crate) body: String,
    pub(crate) attachment: Option<PathBuf>,
}

#[repr(C)]
struct MapiRecipDescW {
    reserved: u32,
    recip_class: u32,
    name: *mut u16,
    address: *mut u16,
    entry_id_size: u32,
    entry_id: *mut core::ffi::c_void,
}

#[repr(C)]
struct MapiFileDescW {
    reserved: u32,
    flags: u32,
    position: u32,
    path_name: *mut u16,
    file_name: *mut u16,
    file_type: *mut core::ffi::c_void,
}

#[repr(C)]
struct MapiMessageW {
    reserved: u32,
    subject: *mut u16,
    note_text: *mut u16,
    message_type: *mut u16,
    date_received: *mut u16,
    conversation_id: *mut u16,
    flags: u32,
    originator: *mut MapiRecipDescW,
    recip_count: u32,
    recips: *mut MapiRecipDescW,
    file_count: u32,
    files: *mut MapiFileDescW,
}

type SendMailW = unsafe extern "system" fn(session: usize, ui_param: usize, message: *mut MapiMessageW, flags: u32, reserved: u32) -> u32;

const MAPI_TO: u32 = 1;
const MAPI_LOGON_UI: u32 = 0x1;
/// The mail program shows the message for the user to finish and send.
const MAPI_DIALOG: u32 = 0x8;

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// A message laid out for MAPISendMailW; the strings live as long as the message.
struct MapiMail {
    _strings: Vec<Vec<u16>>,
    _recipient: Box<MapiRecipDescW>,
    _file: Option<Box<MapiFileDescW>>,
    message: MapiMessageW,
}

impl MapiMail {
    fn new(mail: &OutgoingMail) -> Self {
        let mut strings = vec![wide(&mail.to), wide(&format!("SMTP:{}", mail.to)), wide(&mail.subject), wide(&mail.body)];
        if let Some(path) = &mail.attachment {
            strings.push(wide(&path.to_string_lossy()));
            strings.push(wide(&path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()));
        }
        let pointer = |strings: &mut Vec<Vec<u16>>, index: usize| strings[index].as_mut_ptr();
        let mut recipient = Box::new(MapiRecipDescW {
            reserved: 0, recip_class: MAPI_TO, name: pointer(&mut strings, 0), address: pointer(&mut strings, 1),
            entry_id_size: 0, entry_id: std::ptr::null_mut(),
        });
        let mut file = mail.attachment.as_ref().map(|_| Box::new(MapiFileDescW {
            reserved: 0, flags: 0, position: u32::MAX, path_name: pointer(&mut strings, 4), file_name: pointer(&mut strings, 5),
            file_type: std::ptr::null_mut(),
        }));
        let message = MapiMessageW {
            reserved: 0, subject: pointer(&mut strings, 2), note_text: pointer(&mut strings, 3),
            message_type: std::ptr::null_mut(), date_received: std::ptr::null_mut(), conversation_id: std::ptr::null_mut(),
            flags: 0, originator: std::ptr::null_mut(),
            recip_count: 1, recips: &mut *recipient,
            file_count: u32::from(file.is_some()), files: file.as_mut().map_or(std::ptr::null_mut(), |file| &mut **file as *mut MapiFileDescW),
        };
        Self { _strings: strings, _recipient: recipient, _file: file, message }
    }
}

fn send_mail_function() -> Option<SendMailW> {
    let library = unsafe { LoadLibraryW(w!("mapi32.dll")) }.ok()?;
    let function = unsafe { GetProcAddress(library, s!("MAPISendMailW")) }?;
    Some(unsafe { std::mem::transmute::<unsafe extern "system" fn() -> isize, SendMailW>(function) })
}

/// The default mail program Windows hands Simple MAPI calls to, when one is set.
pub(crate) fn mail_program() -> Option<String> {
    windows::core::link!("advapi32.dll" "system" fn RegGetValueW(
        key: isize, subkey: PCWSTR, value: PCWSTR, flags: u32, kind: *mut u32, data: *mut core::ffi::c_void, size: *mut u32
    ) -> i32);
    const HKEY_CURRENT_USER: isize = 0x8000_0001_u32 as i32 as isize;
    const HKEY_LOCAL_MACHINE: isize = 0x8000_0002_u32 as i32 as isize;
    const RRF_RT_REG_SZ: u32 = 0x2;
    for key in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        let mut buffer = [0u16; 260];
        let mut size = (buffer.len() * 2) as u32;
        let read = unsafe {
            RegGetValueW(key, w!(r"Software\Clients\Mail"), PCWSTR::null(), RRF_RT_REG_SZ, std::ptr::null_mut(), buffer.as_mut_ptr().cast(), &mut size)
        };
        let length = (size as usize / 2).saturating_sub(1).min(buffer.len());
        let name = String::from_utf16_lossy(&buffer[..length]).trim_end_matches('\0').trim().to_owned();
        if read == 0 && !name.is_empty() {
            return Some(name);
        }
    }
    None
}

/// Whether 메일 can be offered: a default mail program and the Unicode Simple MAPI entry point.
pub(crate) fn mail_available() -> bool {
    mail_program().is_some() && send_mail_function().is_some()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MailError {
    /// No mail program, or mapi32.dll without MAPISendMailW.
    Unavailable,
    /// The user stopped it in the mail program (MAPI_USER_ABORT).
    Cancelled,
    /// Any other Simple MAPI error code.
    Failed(u32),
}

/// Sends one message through the default mail program, which may ask the user to sign in.
pub(crate) fn send(owner: HWND, mail: &OutgoingMail) -> Result<(), MailError> {
    let send = send_mail_function().ok_or(MailError::Unavailable)?;
    let mut prepared = MapiMail::new(mail);
    match unsafe { send(0, owner.0 as usize, &mut prepared.message, MAPI_LOGON_UI, 0) } {
        0 => Ok(()),
        1 => Err(MailError::Cancelled),
        code => Err(MailError::Failed(code)),
    }
}

/// Opens a new message with `attachment` and no recipient in the default mail program. It is never
/// sent from here. Returns when the mail program is done with it, which may be after it is sent.
pub(crate) fn compose(subject: &str, attachment: &Path) -> Result<(), MailError> {
    let send = send_mail_function().ok_or(MailError::Unavailable)?;
    let mut prepared = letter(subject, attachment);
    match unsafe { send(0, 0, &mut prepared.message, MAPI_LOGON_UI | MAPI_DIALOG, 0) } {
        0 => Ok(()),
        1 => Err(MailError::Cancelled),
        code => Err(MailError::Failed(code)),
    }
}

fn letter(subject: &str, attachment: &Path) -> MapiMail {
    let mail = OutgoingMail { to: String::new(), subject: subject.to_owned(), body: String::new(), attachment: Some(attachment.to_path_buf()) };
    let mut prepared = MapiMail::new(&mail);
    prepared.message.recip_count = 0;
    prepared.message.recips = std::ptr::null_mut();
    prepared
}

/// A folder for attachments that is removed with its files when dropped.
pub(crate) fn attachment_folder() -> std::io::Result<tempfile::TempDir> {
    tempfile::Builder::new().prefix("jueony-mail-merge-").tempdir()
}

/// Writes one record's merged copy into `folder` under the subject's name.
pub(crate) fn write_attachment(folder: &Path, index: usize, subject: &str, bytes: &[u8]) -> std::io::Result<PathBuf> {
    let record_folder = folder.join(index.to_string());
    std::fs::create_dir_all(&record_folder)?;
    let path = record_folder.join(attachment_name(subject));
    std::fs::write(&path, bytes)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(pairs: &[(&str, &str)]) -> Record {
        pairs.iter().map(|(name, value)| ((*name).to_owned(), (*value).to_owned())).collect()
    }

    fn text(pointer: *mut u16) -> String {
        let mut length = 0;
        while unsafe { *pointer.add(length) } != 0 {
            length += 1;
        }
        String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(pointer, length) })
    }

    #[test]
    fn the_address_field_is_a_name_or_a_number() {
        let records = vec![
            record(&[("이름", "김철수"), ("메일", "kim@example.com")]),
            record(&[("이름", "이영희"), ("메일", "")]),
            record(&[("이름", "박민수"), ("메일", "park at example")]),
            record(&[("이름", "최지우"), ("메일", " choi@example.co.kr ")]),
        ];
        let (found, missing) = addressed(&records, "메일");
        assert_eq!(found, vec![(0, "kim@example.com".to_owned()), (3, "choi@example.co.kr".to_owned())]);
        assert_eq!(missing, 2);
        assert_eq!(addressed(&records, "2").0, found, "field number 2");
        assert!(addressed(&records, "주소").0.is_empty());
        assert!(!valid_address("a@b@c.d") && !valid_address("a@localhost") && !valid_address("a b@c.d"));
        assert_eq!(attachment_name(" 12월 안내: 초대장? "), "12월 안내_ 초대장_.hwpx");
        assert_eq!(attachment_name(""), "메일 머지.hwpx");
    }

    #[test]
    fn a_letter_to_finish_has_its_file_and_nobody_to_go_to() {
        let prepared = letter("보고서", Path::new(r"C:\임시\보고서.hwpx"));
        let message = &prepared.message;
        assert_eq!((message.recip_count, message.recips, message.file_count), (0, std::ptr::null_mut(), 1));
        assert_eq!(text(message.subject), "보고서");
        assert_eq!(text(unsafe { &*message.files }.path_name), r"C:\임시\보고서.hwpx");
    }

    #[test]
    fn a_message_is_laid_out_for_simple_mapi() {
        let folder = attachment_folder().unwrap();
        let path = write_attachment(folder.path(), 3, "안내", b"PK").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"PK");
        let mail = OutgoingMail { to: "kim@example.com".into(), subject: "안내".into(), body: "김철수님께".into(), attachment: Some(path.clone()) };
        let mut prepared = MapiMail::new(&mail);
        let message = &mut prepared.message;
        assert_eq!((message.recip_count, message.file_count), (1, 1));
        assert_eq!((text(message.subject), text(message.note_text)), ("안내".to_owned(), "김철수님께".to_owned()));
        let recipient = unsafe { &*message.recips };
        assert_eq!((recipient.recip_class, text(recipient.address)), (MAPI_TO, "SMTP:kim@example.com".to_owned()));
        let file = unsafe { &*message.files };
        assert_eq!((text(file.path_name), text(file.file_name)), (path.to_string_lossy().into_owned(), "안내.hwpx".to_owned()));
        let plain = MapiMail::new(&OutgoingMail { attachment: None, ..mail });
        assert_eq!((plain.message.file_count, plain.message.files), (0, std::ptr::null_mut()));
        let kept = folder.path().to_path_buf();
        drop(folder);
        assert!(!kept.exists(), "attachments go with their folder");
    }
}
