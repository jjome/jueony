fn attach_mcp_verification_desktop() {
    use std::{ffi::c_void, ptr::null, thread, time::{Duration, Instant}};
    use windows::{
        core::{BOOL, PCWSTR, w},
        Win32::{
            Foundation::{HANDLE, LPARAM, WPARAM},
            UI::WindowsAndMessaging::{
                FindWindowW, GetDlgItem, GetWindowThreadProcessId, IDNO, IDYES,
                PostMessageW, WM_COMMAND,
            },
        },
    };
    windows::core::link!("user32.dll" "system" fn CreateDesktopW(name: PCWSTR, device: PCWSTR,
        mode: *const c_void, flags: u32, access: u32, attrs: *const c_void) -> HANDLE);
    windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> BOOL);

    let choice = match std::env::var("JUEONY_VERIFY_MCP_DECISION").as_deref() {
        Ok("cancel") => IDNO,
        Ok("approve") => IDYES,
        _ => panic!("Expected an explicit synthetic approval decision"),
    };
    let desktop_name: Vec<_> = format!("Jueony-MCP-Verification-{}", std::process::id())
        .encode_utf16().chain([0]).collect();
    let desktop = unsafe { CreateDesktopW(PCWSTR(desktop_name.as_ptr()), PCWSTR::null(), null(), 0, 0x0087, null()) };
    assert!(!desktop.is_invalid());
    assert!(unsafe { SetThreadDesktop(desktop) }.as_bool());
    let address = desktop.0.addr();
    thread::spawn(move || {
        assert!(unsafe { SetThreadDesktop(HANDLE(address as *mut c_void)) }.as_bool());
        let deadline = Instant::now() + Duration::from_secs(12);
        while Instant::now() < deadline {
            if let Ok(dialog) = unsafe { FindWindowW(w!("#32770"), w!("Jueony — MCP edit approval")) } {
                let mut pid = 0;
                unsafe { GetWindowThreadProcessId(dialog, Some(&mut pid)) };
                if pid == std::process::id() && unsafe { GetDlgItem(Some(dialog), choice.0) }.is_ok() {
                    eprintln!("Owned MCP approval dialog answered ID {}", choice.0);
                    unsafe { PostMessageW(Some(dialog), WM_COMMAND, WPARAM(choice.0 as usize), LPARAM(0)) }.unwrap();
                    return;
                }
            }
            thread::sleep(Duration::from_millis(25));
        }
        eprintln!("Timed out waiting for this process's MCP approval dialog");
        std::process::exit(124);
    });
}
