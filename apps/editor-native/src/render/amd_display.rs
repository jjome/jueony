use windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_GETIDLIST_FILTER_CLASS, CM_GETIDLIST_FILTER_PRESENT, CM_Get_Device_ID_List_SizeW,
    CM_Get_Device_ID_ListW, CR_BUFFER_SMALL, CR_SUCCESS,
};
use windows::core::w;

pub(super) fn present() -> bool {
    contains_amd_display(display_ids().as_deref())
}

fn display_ids() -> Option<Vec<u16>> {
    let class = w!("{4d36e968-e325-11ce-bfc1-08002be10318}");
    let flags = CM_GETIDLIST_FILTER_CLASS | CM_GETIDLIST_FILTER_PRESENT;
    // The device list can grow between the size query and the read.
    for _ in 0..2 {
        let mut units = 0;
        if unsafe { CM_Get_Device_ID_List_SizeW(&mut units, class, flags) } != CR_SUCCESS || units == 0 {
            return None;
        }
        let mut ids = Vec::new();
        ids.try_reserve_exact(units as usize).ok()?;
        ids.resize(units as usize, 0);
        match unsafe { CM_Get_Device_ID_ListW(class, &mut ids, flags) } {
            CR_SUCCESS => return Some(ids),
            CR_BUFFER_SMALL => continue,
            _ => return None,
        }
    }
    None
}

fn contains_amd_display(ids: Option<&[u16]>) -> bool {
    let Some(ids) = ids.filter(|ids| ids.ends_with(&[0, 0])) else { return false };
    ids.split(|&unit| unit == 0)
        .take_while(|id| !id.is_empty())
        .any(|id| {
            let mut parts = id.split(|&unit| unit == u16::from(b'\\'));
            let Some(bus) = parts.next() else { return false };
            let Some(device) = parts.next() else { return false };
            let vendor = device.split(|&unit| unit == u16::from(b'&')).next().unwrap_or_default();
            ascii_eq(bus, b"PCI") && ascii_eq(vendor, b"VEN_1002")
        })
}

fn ascii_eq(units: &[u16], ascii: &[u8]) -> bool {
    units.len() == ascii.len() && units.iter().zip(ascii).all(|(&unit, &byte)| {
        u8::try_from(unit).is_ok_and(|unit| unit.eq_ignore_ascii_case(&byte))
    })
}

#[cfg(test)]
mod tests {
    use super::contains_amd_display;

    fn multi_sz(ids: &[&str]) -> Vec<u16> {
        ids.iter().flat_map(|id| id.encode_utf16().chain([0])).chain([0]).collect()
    }

    #[test]
    fn empty_or_failed_query_keeps_default() {
        assert!(!contains_amd_display(None));
        assert!(!contains_amd_display(Some(&[])));
        assert!(!contains_amd_display(Some(&multi_sz(&[]))));
        assert!(!contains_amd_display(Some(&[0, 0])));
    }

    #[test]
    fn other_vendors_and_lookalikes_keep_default() {
        let ids = multi_sz(&[
            r"PCI\VEN_8086&DEV_1234\1",
            r"PCI\VEN_10020&DEV_1234\2",
            r"ROOT\VEN_1002&DEV_1234\3",
            r"PCI\VEN_10DE&DEV_1234\VEN_1002",
        ]);
        assert!(!contains_amd_display(Some(&ids)));
    }

    #[test]
    fn mixed_list_matches_present_amd_pci_device_case_insensitively() {
        let ids = multi_sz(&[r"PCI\VEN_8086&DEV_1234\1", r"pci\ven_1002&dev_1234\2"]);
        assert!(contains_amd_display(Some(&ids)));
        assert!(!contains_amd_display(Some(&ids[..ids.len() - 1])));
    }
}
