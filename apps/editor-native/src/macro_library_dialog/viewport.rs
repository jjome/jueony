use std::mem::size_of;

use windows::Win32::{
    Foundation::{HWND, LPARAM, POINT, RECT, WPARAM},
    Graphics::Gdi::{ClientToScreen, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow},
    UI::{Controls::SetScrollInfo, WindowsAndMessaging::{
        BeginDeferWindowPos, DeferWindowPos, EndDeferWindowPos, GW_CHILD, GW_HWNDNEXT, GW_OWNER, GWL_STYLE,
        GetClientRect, GetScrollInfo, GetWindow, GetWindowLongPtrW,
        GetWindowRect, MapDialogRect, SB_BOTTOM, SB_HORZ, SB_LINEDOWN, SB_LINEUP, SB_PAGEDOWN, SB_PAGEUP,
        SB_THUMBPOSITION, SB_THUMBTRACK, SB_TOP, SB_VERT, SCROLLBAR_COMMAND, SCROLLINFO,
        SIF_DISABLENOSCROLL, SIF_PAGE, SIF_POS, SIF_RANGE, SIF_TRACKPOS, SWP_FRAMECHANGED,
        SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos, WM_HSCROLL,
        WM_MOUSEHWHEEL, WM_MOUSEWHEEL, WS_HSCROLL, WS_VSCROLL,
    }},
};
use windows::core::Error;

use super::MacroLibraryDialogError;

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
thread_local! {
    pub(crate) static TEST_CATALOG_WORK_AREA: std::cell::Cell<Option<RECT>> = const { std::cell::Cell::new(None) };
}

pub(super) struct CatalogViewport {
    children: Vec<(HWND, RECT)>,
    content: RECT,
    client: RECT,
    offset: POINT,
    line: POINT,
}

fn work_area(window: HWND) -> Result<RECT, MacroLibraryDialogError> {
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    if let Some(area) = TEST_CATALOG_WORK_AREA.get() { return Ok(area); }

    let owner = unsafe { GetWindow(window, GW_OWNER)? };
    let monitor = unsafe { MonitorFromWindow(owner, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    if !unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() { return Err(Error::from_thread().into()); }
    Ok(info.rcWork)
}

impl CatalogViewport {
    pub(super) fn fit(window: HWND) -> Result<Option<Self>, MacroLibraryDialogError> {
        let area = work_area(window)?;
        let mut frame = RECT::default();
        unsafe { GetWindowRect(window, &mut frame)? };
        let natural = (frame.right - frame.left, frame.bottom - frame.top);
        let width = natural.0.min(area.right - area.left);
        let height = natural.1.min(area.bottom - area.top);
        if width <= 0 || height <= 0 { return Err(MacroLibraryDialogError::DisplayUnavailable); }
        let left = frame.left.clamp(area.left, area.right - width);
        let top = frame.top.clamp(area.top, area.bottom - height);
        let flags = SWP_NOACTIVATE | SWP_NOZORDER;

        let mut content = RECT::default();
        let mut line = RECT { right: 12, bottom: 12, ..Default::default() };
        unsafe { GetClientRect(window, &mut content)?; MapDialogRect(window, &mut line)?; }
        let natural_client = content;
        let mut origin = POINT::default();
        if !unsafe { ClientToScreen(window, &mut origin) }.as_bool() { return Err(Error::from_thread().into()); }
        let mut children = Vec::new();
        let mut next = unsafe { GetWindow(window, GW_CHILD) }.ok();
        while let Some(child) = next {
            let mut rect = RECT::default();
            unsafe { GetWindowRect(child, &mut rect)? };
            let relative = RECT { left: rect.left - origin.x, right: rect.right - origin.x,
                top: rect.top - origin.y, bottom: rect.bottom - origin.y };
            children.push((child, relative));
            content.right = content.right.max(relative.right);
            content.bottom = content.bottom.max(relative.bottom);
            next = unsafe { GetWindow(child, GW_HWNDNEXT) }.ok();
        }
        if (width, height) == natural && (content.right, content.bottom) == (natural_client.right, natural_client.bottom) {
            if (left, top) != (frame.left, frame.top) {
                unsafe { SetWindowPos(window, None, left, top, width, height, flags)? };
            }
            return Ok(None);
        }

        unsafe {
            let style = GetWindowLongPtrW(window, GWL_STYLE);
            SetWindowLongPtrW(window, GWL_STYLE, style | (WS_HSCROLL | WS_VSCROLL).0 as isize);
            SetWindowPos(window, None, left, top, width, height, flags | SWP_FRAMECHANGED)?;
        }
        let mut client = RECT::default();
        unsafe { GetClientRect(window, &mut client)? };
        if client.right <= 0 || client.bottom <= 0 { return Err(MacroLibraryDialogError::DisplayUnavailable); }
        let viewport = Self { children, content, client, offset: POINT::default(), line: POINT { x: line.right, y: line.bottom } };
        viewport.update_scrollbars(window);
        Ok(Some(viewport))
    }

    pub(super) fn reveal(&mut self, window: HWND, child: HWND) -> Result<(), MacroLibraryDialogError> {
        let Some((_, rect)) = self.children.iter().find(|(control, _)| *control == child) else { return Ok(()) };
        let nearest = |offset: i32, near: i32, far: i32, room: i32| {
            if near < offset { near } else { offset.max(far - room).min(near) }
        };
        self.move_to(window, POINT {
            x: nearest(self.offset.x, rect.left, rect.right, self.client.right),
            y: nearest(self.offset.y, rect.top, rect.bottom, self.client.bottom),
        })
    }

    pub(super) fn scroll(&mut self, window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> Result<(), MacroLibraryDialogError> {
        let horizontal = matches!(message, WM_HSCROLL | WM_MOUSEHWHEEL);
        let (bar, extent, room, current, line) = if horizontal {
            (SB_HORZ, self.content.right, self.client.right, self.offset.x, self.line.x)
        } else {
            (SB_VERT, self.content.bottom, self.client.bottom, self.offset.y, self.line.y)
        };
        let target = if matches!(message, WM_MOUSEWHEEL | WM_MOUSEHWHEEL) {
            let delta = i32::from((word.0 >> 16) as i16) * 3 * line / 120;
            if horizontal { current + delta } else { current - delta }
        } else {
            if parameter.0 != 0 { return Ok(()); }
            match SCROLLBAR_COMMAND(i32::from(word.0 as u16)) {
                SB_TOP => 0,
                SB_BOTTOM => extent,
                SB_LINEUP => current - line,
                SB_LINEDOWN => current + line,
                SB_PAGEUP => current - room,
                SB_PAGEDOWN => current + room,
                SB_THUMBPOSITION | SB_THUMBTRACK => {
                    let mut info = SCROLLINFO { cbSize: size_of::<SCROLLINFO>() as u32, fMask: SIF_TRACKPOS, ..Default::default() };
                    unsafe { GetScrollInfo(window, bar, &mut info)? };
                    info.nTrackPos
                }
                _ => return Ok(()),
            }
        };
        self.move_to(window, if horizontal { POINT { x: target, ..self.offset } } else { POINT { y: target, ..self.offset } })
    }

    fn move_to(&mut self, window: HWND, target: POINT) -> Result<(), MacroLibraryDialogError> {
        let x = target.x.clamp(0, (self.content.right - self.client.right).max(0));
        let y = target.y.clamp(0, (self.content.bottom - self.client.bottom).max(0));
        if (x, y) == (self.offset.x, self.offset.y) { return Ok(()); }
        let mut moves = unsafe { BeginDeferWindowPos(self.children.len() as i32)? };
        for (child, rect) in &self.children {
            moves = unsafe { DeferWindowPos(moves, *child, None, rect.left - x, rect.top - y, 0, 0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE)? };
        }
        unsafe { EndDeferWindowPos(moves)? };
        self.offset = POINT { x, y };
        self.update_scrollbars(window);
        Ok(())
    }

    fn update_scrollbars(&self, window: HWND) {
        for (bar, extent, room, offset) in [
            (SB_HORZ, self.content.right, self.client.right, self.offset.x),
            (SB_VERT, self.content.bottom, self.client.bottom, self.offset.y),
        ] {
            let info = SCROLLINFO { cbSize: size_of::<SCROLLINFO>() as u32,
                fMask: SIF_RANGE | SIF_PAGE | SIF_POS | SIF_DISABLENOSCROLL,
                nMin: 0, nMax: extent - 1, nPage: room as u32, nPos: offset, ..Default::default() };
            unsafe { SetScrollInfo(window, bar, &info, true); }
        }
    }
}
