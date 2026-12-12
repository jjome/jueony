//! 메일 머지's Outlook 주소록: the contacts of classic Outlook's default 연락처 folder, read through
//! Outlook's own automation (MAPI namespace → default contacts folder → items) when the user picks
//! that data source. Nothing is read otherwise, and nothing is sent anywhere.

use std::mem::ManuallyDrop;

use windows::Win32::System::Com::{
    CLSCTX_LOCAL_SERVER, CLSIDFromProgID, CoCreateInstance, DISPATCH_FLAGS, DISPATCH_METHOD, DISPATCH_PROPERTYGET, DISPPARAMS,
    IDispatch,
};
use windows::Win32::System::Variant::{VARIANT, VT_BSTR, VT_DISPATCH, VT_I4, VariantClear};
use windows::core::{GUID, Interface, PCWSTR, w};

use crate::mail_merge_data::Record;

/// Outlook's olFolderContacts.
const CONTACTS_FOLDER: i32 = 10;

/// The contact properties a record takes, with the field names the merge offers for them.
pub(crate) const FIELDS: [(&str, &str); 10] = [
    ("이름", "FullName"),
    ("성", "LastName"),
    ("이름(성 제외)", "FirstName"),
    ("회사", "CompanyName"),
    ("부서", "Department"),
    ("직함", "JobTitle"),
    ("전자 우편", "Email1Address"),
    ("회사 전화", "BusinessTelephoneNumber"),
    ("휴대폰", "MobileTelephoneNumber"),
    ("회사 주소", "BusinessAddress"),
];

/// Whether classic Outlook's automation is registered on this PC.
pub(crate) fn outlook_available() -> bool {
    unsafe { CLSIDFromProgID(w!("Outlook.Application")) }.is_ok()
}

/// One contact as a merge record, from its property values in `FIELDS` order.
pub(crate) fn contact_record(values: &[String]) -> Option<Record> {
    let record: Record = FIELDS.iter().zip(values).map(|((name, _), value)| ((*name).to_owned(), value.trim().to_owned())).collect();
    record.iter().any(|(_, value)| !value.is_empty()).then_some(record)
}

/// The contacts of Outlook's default 연락처 folder.
pub(crate) fn read_contacts() -> Result<Vec<Record>, String> {
    let fail = |what: &str| format!("Outlook 연락처를 읽지 못했습니다({what}).");
    let clsid = unsafe { CLSIDFromProgID(w!("Outlook.Application")) }.map_err(|_| "이 PC에는 Outlook이 없습니다.".to_owned())?;
    let application: IDispatch = unsafe { CoCreateInstance(&clsid, None, CLSCTX_LOCAL_SERVER) }.map_err(|_| fail("Outlook 시작"))?;
    let namespace = call(&application, "GetNamespace", DISPATCH_METHOD, &[Arg::Text("MAPI")]).and_then(dispatch).ok_or_else(|| fail("MAPI"))?;
    let folder = call(&namespace, "GetDefaultFolder", DISPATCH_METHOD, &[Arg::Number(CONTACTS_FOLDER)]).and_then(dispatch).ok_or_else(|| fail("연락처 폴더"))?;
    let items = call(&folder, "Items", DISPATCH_PROPERTYGET, &[]).and_then(dispatch).ok_or_else(|| fail("항목"))?;
    let count = call(&items, "Count", DISPATCH_PROPERTYGET, &[]).and_then(number).unwrap_or(0);
    let mut records = Vec::new();
    for index in 1..=count {
        let Some(item) = call(&items, "Item", DISPATCH_METHOD, &[Arg::Number(index)]).and_then(dispatch) else { continue };
        // Distribution lists and other items lack the contact properties; they are left out.
        let values: Option<Vec<String>> = FIELDS.iter().map(|(_, property)| call(&item, property, DISPATCH_PROPERTYGET, &[]).map(text)).collect();
        if let Some(record) = values.as_deref().and_then(contact_record) {
            records.push(record);
        }
    }
    Ok(records)
}

enum Arg<'a> {
    Text(&'a str),
    Number(i32),
}

/// Calls `name` on `object` (a method or a property get) with `args`, returning the result.
fn call(object: &IDispatch, name: &str, flags: DISPATCH_FLAGS, args: &[Arg<'_>]) -> Option<VARIANT> {
    let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
    let names = [PCWSTR(wide.as_ptr())];
    let mut id = 0;
    unsafe { object.GetIDsOfNames(&GUID::zeroed(), names.as_ptr(), 1, 0x0409, &mut id) }.ok()?;
    // Arguments go in reverse order.
    let mut values: Vec<VARIANT> = args.iter().rev().map(|arg| {
        let mut value = VARIANT::default();
        unsafe {
            let inner = &mut *value.Anonymous.Anonymous;
            match arg {
                Arg::Text(text) => {
                    inner.vt = VT_BSTR;
                    inner.Anonymous.bstrVal = ManuallyDrop::new(windows::core::BSTR::from(*text));
                }
                Arg::Number(number) => {
                    inner.vt = VT_I4;
                    inner.Anonymous.lVal = *number;
                }
            }
        }
        value
    }).collect();
    let parameters = DISPPARAMS {
        rgvarg: values.as_mut_ptr(), rgdispidNamedArgs: std::ptr::null_mut(), cArgs: values.len() as u32, cNamedArgs: 0,
    };
    let mut result = VARIANT::default();
    let called = unsafe { object.Invoke(id, &GUID::zeroed(), 0x0409, flags, &parameters, Some(&mut result), None, None) };
    for value in &mut values {
        let _ = unsafe { VariantClear(value) };
    }
    called.ok().map(|()| result)
}

fn dispatch(mut value: VARIANT) -> Option<IDispatch> {
    let object = unsafe {
        let inner = &*value.Anonymous.Anonymous;
        (inner.vt == VT_DISPATCH).then(|| (*inner.Anonymous.pdispVal).clone()).flatten()
    };
    let _ = unsafe { VariantClear(&mut value) };
    object.and_then(|object| object.cast().ok())
}

fn number(mut value: VARIANT) -> Option<i32> {
    let number = unsafe {
        let inner = &*value.Anonymous.Anonymous;
        (inner.vt == VT_I4).then(|| inner.Anonymous.lVal)
    };
    let _ = unsafe { VariantClear(&mut value) };
    number
}

fn text(mut value: VARIANT) -> String {
    let text = unsafe {
        let inner = &*value.Anonymous.Anonymous;
        (inner.vt == VT_BSTR).then(|| inner.Anonymous.bstrVal.to_string())
    };
    let _ = unsafe { VariantClear(&mut value) };
    text.unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_contact_becomes_a_record_with_the_merge_field_names() {
        let values: Vec<String> = ["홍길동", "홍", "길동", "회사", "", "", "a@example.com", "", "", ""].iter().map(|value| (*value).to_owned()).collect();
        let record = contact_record(&values).unwrap();
        assert_eq!(record.len(), FIELDS.len());
        assert_eq!(record[0], ("이름".to_owned(), "홍길동".to_owned()));
        assert_eq!(record[6], ("전자 우편".to_owned(), "a@example.com".to_owned()));
        let empty = vec![String::new(); FIELDS.len()];
        assert!(contact_record(&empty).is_none(), "an item with no contact values is left out");
    }
}
