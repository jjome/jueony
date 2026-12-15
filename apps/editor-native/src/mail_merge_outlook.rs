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

/// The contact properties a record takes, under the names of Hangul 2024's 주소록 필드 선택하기 list
/// (12-15, in its order), so a document's 주소록 fields are filled by their own names.
pub(crate) const FIELDS: [(&str, &str); 25] = [
    ("표시", "FullName"), ("성", "LastName"), ("이름", "FirstName"), ("애칭", "NickName"), ("직함", "JobTitle"),
    ("회사", "CompanyName"), ("부서", "Department"), ("배우자", "Spouse"), ("휴대폰", "MobileTelephoneNumber"),
    ("호출기", "PagerNumber"), ("전자 우편", "Email1Address"), ("집_국가/지역", "HomeAddressCountry"),
    ("집_시/도", "HomeAddressState"), ("집_구/군/시", "HomeAddressCity"), ("집_주소", "HomeAddressStreet"),
    ("집_전화", "HomeTelephoneNumber"), ("집_팩스", "HomeFaxNumber"), ("집_우편 번호", "HomeAddressPostalCode"),
    ("회사_국가/지역", "BusinessAddressCountry"), ("회사_시/도", "BusinessAddressState"),
    ("회사_구/군/시", "BusinessAddressCity"), ("회사_주소", "BusinessAddressStreet"), ("회사_전화", "BusinessTelephoneNumber"),
    ("회사_팩스", "BusinessFaxNumber"), ("회사_우편 번호", "BusinessAddressPostalCode"),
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
        let mut values = vec![String::new(); FIELDS.len()];
        for (index, value) in [(0, "홍길동"), (1, "홍"), (2, "길동"), (5, "회사"), (10, " a@example.com "), (21, "세종대로 1")] {
            values[index] = value.to_owned();
        }
        let record = contact_record(&values).unwrap();
        assert_eq!(record.len(), FIELDS.len());
        assert_eq!(record[0], ("표시".to_owned(), "홍길동".to_owned()));
        assert_eq!(record[2], ("이름".to_owned(), "길동".to_owned()));
        assert_eq!(record[10], ("전자 우편".to_owned(), "a@example.com".to_owned()));
        assert_eq!(record[21], ("회사_주소".to_owned(), "세종대로 1".to_owned()));
        // The same names, in the same order, as Hangul's 주소록 list.
        let labels: Vec<&str> = jueony_editor_native::mail_merge_address_fields().iter().map(|(label, _)| *label).collect();
        assert_eq!(labels, FIELDS.map(|(name, _)| name));
        let empty = vec![String::new(); FIELDS.len()];
        assert!(contact_record(&empty).is_none(), "an item with no contact values is left out");
    }
}
