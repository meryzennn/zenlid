//! Files in and out of the notch through OLE drag and drop.
//!
//! The shelf only keeps locations. Accepting a drop never offers a move, so the source
//! has no reason to delete anything, and only a drag with Shift held can relocate a file.

use super::*;
use crate::render::menu::Entry;
use std::{cell::RefCell, ffi::c_void};
use windows::{
    Win32::{
        Foundation::{E_NOINTERFACE, GlobalFree, POINTL, S_OK},
        System::{
            Com::{
                CLSCTX_INPROC_SERVER, CoCreateInstance, DVASPECT_CONTENT, FORMATETC, IDataObject,
                TYMED_HGLOBAL,
            },
            DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData},
            Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock},
            Ole::{
                CF_HDROP, CF_UNICODETEXT, CLIPBOARD_FORMAT, DROPEFFECT, DROPEFFECT_COPY,
                DROPEFFECT_LINK, DROPEFFECT_MOVE, DROPEFFECT_NONE, IDropTarget, IDropTarget_Vtbl,
                OleInitialize, OleUninitialize, RegisterDragDrop, ReleaseStgMedium, RevokeDragDrop,
            },
            SystemServices::MODIFIERKEYS_FLAGS,
        },
        UI::{
            Input::KeyboardAndMouse::{
                GetDoubleClickTime, GetKeyState, ReleaseCapture, SetCapture, VK_SHIFT,
            },
            Shell::{
                BHID_DataObject, CLSID_DragDropHelper, DragQueryFileW, HDROP, IDropTargetHelper,
                IShellItem, SHCreateItemFromParsingName, SHDoDragDrop,
            },
        },
    },
    core::{GUID, HRESULT, HSTRING, IUnknown, IUnknown_Vtbl, Interface},
};
use zenlid_core::{clips::Copied, icons::Icon};

thread_local! {
    /// The window that takes drops on this thread.
    static WINDOW: Cell<Option<HWND>> = const { Cell::new(None) };
    static ACCEPTS: Cell<bool> = const { Cell::new(false) };
    /// Draws the source's drag picture above our window.
    static HELPER: RefCell<Option<IDropTargetHelper>> = const { RefCell::new(None) };
}

/// A COM object without state, so it can live forever and ignore its reference count.
#[repr(C)]
struct Zone(&'static IDropTarget_Vtbl);

static ZONE: Zone = Zone(&IDropTarget_Vtbl {
    base__: IUnknown_Vtbl {
        QueryInterface: query,
        AddRef: count,
        Release: count,
    },
    DragEnter: enter,
    DragOver: over,
    DragLeave: leave,
    Drop: drop_files,
});

unsafe extern "system" fn query(
    this: *mut c_void,
    iid: *const GUID,
    out: *mut *mut c_void,
) -> HRESULT {
    // SAFETY: COM passes a valid IID and output slot. The static object never goes away.
    unsafe {
        let known = *iid == IDropTarget::IID || *iid == IUnknown::IID;
        *out = if known { this } else { std::ptr::null_mut() };
        if known { S_OK } else { E_NOINTERFACE }
    }
}

unsafe extern "system" fn count(_: *mut c_void) -> u32 {
    1
}

fn notch<R>(work: impl FnOnce(&Notch, HWND) -> R) -> Option<R> {
    let hwnd = WINDOW.get()?;
    // SAFETY: OLE calls arrive on the window's thread between registration and WM_DESTROY,
    // while its user data still points to the live Notch.
    let state = unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Notch).as_ref() }?;
    Some(work(state, hwnd))
}

fn helper(work: impl FnOnce(&IDropTargetHelper) -> Result<()>) {
    // Calling out can reenter this thread, so do not hold the borrow.
    if let Some(helper) = HELPER.with_borrow(Clone::clone) {
        let _ = work(&helper);
    }
}

const FILES: FORMATETC = FORMATETC {
    cfFormat: CF_HDROP.0,
    ptd: std::ptr::null_mut(),
    dwAspect: DVASPECT_CONTENT.0,
    lindex: -1,
    tymed: TYMED_HGLOBAL.0 as u32,
};

/// Never a move: the source would delete files that the shelf only points to.
fn effect(allowed: DROPEFFECT) -> DROPEFFECT {
    [DROPEFFECT_COPY, DROPEFFECT_LINK]
        .into_iter()
        .find(|e| allowed.0 & e.0 != 0)
        .unwrap_or(DROPEFFECT_NONE)
}
fn drop_effect(allowed: DROPEFFECT, has_files: bool) -> DROPEFFECT {
    if has_files {
        effect(allowed)
    } else {
        DROPEFFECT_NONE
    }
}

unsafe extern "system" fn enter(
    _: *mut c_void,
    data: *mut c_void,
    _: MODIFIERKEYS_FLAGS,
    at: POINTL,
    result: *mut DROPEFFECT,
) -> HRESULT {
    // SAFETY: OLE lends the data object and result slot for this call.
    unsafe {
        let data = IDataObject::from_raw_borrowed(&data);
        let chosen = effect(*result);
        let accepts = chosen != DROPEFFECT_NONE
            && data.is_some_and(|data| data.QueryGetData(&FILES) == S_OK)
            && notch(|n, hwnd| n.offer(hwnd)).unwrap_or(false);
        ACCEPTS.set(accepts);
        *result = if accepts { chosen } else { DROPEFFECT_NONE };
        if let (Some(data), Some(hwnd)) = (data, WINDOW.get()) {
            let at = POINT { x: at.x, y: at.y };
            helper(|h| h.DragEnter(hwnd, data, &at, *result));
        }
    }
    S_OK
}

unsafe extern "system" fn over(
    _: *mut c_void,
    _: MODIFIERKEYS_FLAGS,
    at: POINTL,
    result: *mut DROPEFFECT,
) -> HRESULT {
    // SAFETY: OLE lends the result slot for this call.
    unsafe {
        *result = if ACCEPTS.get() {
            effect(*result)
        } else {
            DROPEFFECT_NONE
        };
        let at = POINT { x: at.x, y: at.y };
        helper(|h| h.DragOver(&at, *result));
    }
    S_OK
}

unsafe extern "system" fn leave(_: *mut c_void) -> HRESULT {
    // SAFETY: The helper is only told that the drag has left.
    helper(|h| unsafe { h.DragLeave() });
    if ACCEPTS.replace(false) {
        notch(|n, hwnd| n.receive(hwnd, Vec::new()));
    }
    S_OK
}

unsafe extern "system" fn drop_files(
    _: *mut c_void,
    data: *mut c_void,
    _: MODIFIERKEYS_FLAGS,
    at: POINTL,
    result: *mut DROPEFFECT,
) -> HRESULT {
    // SAFETY: OLE lends the data object and result slot for this call.
    unsafe {
        let data = IDataObject::from_raw_borrowed(&data);
        let accepts = ACCEPTS.replace(false);
        let paths = if accepts {
            data.map(paths).unwrap_or_default()
        } else {
            Vec::new()
        };
        *result = drop_effect(*result, !paths.is_empty());
        if let Some(data) = data {
            let at = POINT { x: at.x, y: at.y };
            helper(|h| h.Drop(data, &at, *result));
        }
        if accepts {
            notch(|n, hwnd| n.receive(hwnd, paths));
        }
    }
    S_OK
}

fn paths(data: &IDataObject) -> Vec<String> {
    // SAFETY: The medium stays owned here until it is released, after the last read. Each
    // buffer has the length that the shell reported, including the terminator.
    unsafe {
        let Ok(mut medium) = data.GetData(&FILES) else {
            return Vec::new();
        };
        let list = HDROP(medium.u.hGlobal.0);
        let paths = (0..DragQueryFileW(list, u32::MAX, None))
            .filter_map(|index| {
                let mut name = vec![0; DragQueryFileW(list, index, None) as usize + 1];
                let length = DragQueryFileW(list, index, Some(&mut name)) as usize;
                String::from_utf16(&name[..length]).ok()
            })
            .collect();
        ReleaseStgMedium(&mut medium);
        paths
    }
}

pub(super) fn register(hwnd: HWND) -> Result<()> {
    // SAFETY: This is the window's thread. `unregister` balances both calls.
    unsafe {
        OleInitialize(None)?;
        WINDOW.set(Some(hwnd));
        HELPER.set(CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER).ok());
        let zone = std::ptr::from_ref(&ZONE).cast_mut().cast::<c_void>();
        let zone = IDropTarget::from_raw_borrowed(&zone).expect("static object");
        RegisterDragDrop(hwnd, zone)
    }
}

/// Call before the window goes away.
pub(super) fn unregister(hwnd: HWND) {
    if WINDOW.take().is_some() {
        HELPER.take();
        // SAFETY: The window is still live on its own thread.
        unsafe {
            let _ = RevokeDragDrop(hwnd);
            OleUninitialize();
        }
    }
}

/// The `CF_HDROP` layout: a 20-byte header, then a list of terminated UTF-16 paths.
fn drop_list(paths: &[String]) -> Vec<u8> {
    let header = [20u32, 0, 0, 0, 1];
    let units = paths.iter().flat_map(|path| path.encode_utf16().chain([0]));
    header
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .chain(units.chain([0]).flat_map(u16::to_le_bytes))
        .collect()
}

fn copy_text(hwnd: HWND, text: &str) -> Result<()> {
    let units = text.encode_utf16().chain([0]);
    let bytes: Vec<u8> = units.flat_map(u16::to_le_bytes).collect();
    copy(hwnd, CF_UNICODETEXT, &bytes)
}

fn copy(hwnd: HWND, format: CLIPBOARD_FORMAT, bytes: &[u8]) -> Result<()> {
    // SAFETY: The block has room for the bytes. The clipboard owns it after success.
    unsafe {
        let block = GlobalAlloc(GMEM_MOVEABLE, bytes.len())?;
        let target = GlobalLock(block);
        if target.is_null() {
            let _ = GlobalFree(Some(block));
            return Err(Error::from_thread());
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), target.cast(), bytes.len());
        let _ = GlobalUnlock(block);
        let stored = OpenClipboard(Some(hwnd)).and_then(|()| {
            let stored = EmptyClipboard()
                .and_then(|()| SetClipboardData(format.0.into(), Some(HANDLE(block.0))));
            let _ = CloseClipboard();
            stored
        });
        if stored.is_err() {
            let _ = GlobalFree(Some(block));
        }
        stored.map(|_| ())
    }
}

fn pointer(position: LPARAM) -> POINT {
    POINT {
        x: (position.0 as i16).into(),
        y: ((position.0 >> 16) as i16).into(),
    }
}

fn shelf_item(pressed: Option<(Target, Option<DemoSession>)>) -> Option<u64> {
    match pressed {
        Some((Target::Live(Action::Shelf(ShelfAction::Item(id))), _)) => Some(id),
        _ => None,
    }
}

impl Notch {
    /// Whether the pointer holds a shelf item that is not being dragged yet.
    pub(super) fn holding(&self) -> bool {
        shelf_item(self.pressed.get()).is_some()
    }

    /// Opens the shelf for files that are dragged over the notch.
    fn offer(&self, hwnd: HWND) -> bool {
        let Some(cell) = &self.dashboard else {
            return false;
        };
        if self.dragging.get() || !cell.borrow().page_enabled(Page::Shelf) {
            return false;
        }
        self.cancel_timer(hwnd);
        {
            let mut d = cell.borrow_mut();
            d.dropping = true;
            d.copies.shown = false;
        }
        self.navigate(hwnd, Page::Shelf).is_ok()
    }

    /// Ends an offer. No paths means that the drag has left.
    fn receive(&self, hwnd: HWND, paths: Vec<String>) {
        if let Some(cell) = &self.dashboard {
            let mut d = cell.borrow_mut();
            d.dropping = false;
            if !paths.is_empty() {
                d.shelf_add(paths);
            }
        }
        let _ = self.update_live(hwnd, false);
        self.refresh_hover(hwnd, pointer_inside(hwnd));
    }

    /// Whether the pointer has pulled the held item far enough to mean a drag.
    pub(super) fn starts_drag(&self, position: LPARAM) -> bool {
        let at = pointer(position);
        let start = self.press_at.get();
        // SAFETY: These calls only read system metrics.
        let (dx, dy) = unsafe { (GetSystemMetrics(SM_CXDRAG), GetSystemMetrics(SM_CYDRAG)) };
        self.holding() && (at.x.abs_diff(start.x) > dx as u32 || at.y.abs_diff(start.y) > dy as u32)
    }

    /// Follows the pointer outside the notch, so a quick pull still becomes a drag.
    pub(super) fn hold_item(&self, hwnd: HWND, position: LPARAM) {
        self.press_at.set(pointer(position));
        // SAFETY: The capture is scoped to this press on our own live window.
        unsafe {
            let _ = SetCapture(hwnd);
        }
    }

    pub(super) fn let_go(&self, hwnd: HWND) {
        // SAFETY: The press has ended and no state is borrowed across capture notifications.
        unsafe {
            let _ = ReleaseCapture();
        }
        self.refresh_hover(hwnd, pointer_inside(hwnd));
    }

    /// Runs until the user drops or cancels. Messages keep arriving, so nothing is borrowed.
    pub(super) fn drag_out(&self, hwnd: HWND) -> Result<()> {
        let (Some(id), Some(cell)) = (shelf_item(self.pressed.take()), &self.dashboard) else {
            return Ok(());
        };
        let path = {
            let d = cell.borrow();
            let missing = d.looks.get(&id).is_some_and(|look| look.missing);
            d.shelf
                .get(id)
                .filter(|_| !missing)
                .map(|item| HSTRING::from(&item.path))
        };
        // SAFETY: This thread initialized OLE and owns the window and the capture.
        let (moving, result) = unsafe {
            let _ = ReleaseCapture();
            let moving = GetKeyState(VK_SHIFT.0.into()) < 0;
            let Some(path) = path else {
                return self.update_live(hwnd, false);
            };
            let allowed = if moving {
                DROPEFFECT_MOVE
            } else {
                DROPEFFECT_COPY | DROPEFFECT_LINK
            };
            self.dragging.set(true);
            let result = SHCreateItemFromParsingName(&path, None)
                .and_then(|item: IShellItem| item.BindToHandler(None, &BHID_DataObject))
                .and_then(|data: IDataObject| SHDoDragDrop(Some(hwnd), &data, None, allowed));
            self.dragging.set(false);
            (moving, result)
        };
        {
            let mut d = cell.borrow_mut();
            let dropped = result.is_ok_and(|effect| effect != DROPEFFECT_NONE);
            d.shelf_dragged(id, dropped, moving);
        }
        self.refresh_hover(hwnd, pointer_inside(hwnd));
        self.update_live(hwnd, false)
    }

    /// Opens an item on the second click.
    pub(super) fn click_item(&self, id: u64) {
        let now = Instant::now();
        // SAFETY: This only reads a system setting.
        let limit = Duration::from_millis(unsafe { GetDoubleClickTime() }.into());
        let second = self
            .last_click
            .take()
            .is_some_and(|(last, at)| last == id && now.duration_since(at) <= limit);
        if second {
            self.shelf_command(id, Command::Open);
        } else {
            self.last_click.set(Some((id, now)));
        }
    }

    /// Puts an earlier copy back on the clipboard.
    pub(super) fn take_clip(&self, hwnd: HWND, id: u64) {
        let Some(cell) = &self.dashboard else { return };
        let now = Instant::now();
        let what = {
            let d = cell.borrow();
            // The second half of a double-click could hit the row that took this place.
            let fresh = d.taken(now).is_none();
            d.copies
                .list
                .get(id)
                .filter(|_| fresh)
                .map(|clip| clip.what.clone())
        };
        let done = match what.as_deref() {
            Some(Copied::Text(text)) => copy_text(hwnd, text),
            Some(Copied::Files(paths)) => copy(hwnd, CF_HDROP, &drop_list(paths)),
            None => return,
        };
        // Another program can hold the clipboard. Without the mark, the user can try again.
        if done.is_ok() {
            cell.borrow_mut().take(id, now);
        }
    }

    fn shelf_command(&self, id: u64, command: impl FnOnce(String) -> Command) {
        if let Some(cell) = &self.dashboard {
            let d = cell.borrow();
            if let Some(item) = d.shelf.get(id) {
                d.send(command(item.path.clone()));
            }
        }
    }

    pub(super) fn shelf_menu(&self, hwnd: HWND, id: u64) -> Result<()> {
        let Some(cell) = &self.dashboard else {
            return Ok(());
        };
        let present = !cell
            .borrow()
            .looks
            .get(&id)
            .is_some_and(|look| look.missing);
        let choice = self.popup(
            hwnd,
            &[
                ("Open", Icon::Open, present),
                ("Show in folder", Icon::Folder, present),
                ("Copy", Icon::Copy, present),
                ("Copy path", Icon::Path, true),
                ("Remove from shelf", Icon::Trash, true),
            ]
            .map(|(label, icon, enabled)| Entry {
                label,
                icon,
                enabled,
            }),
        )?;
        let path = cell.borrow().shelf.get(id).map(|item| item.path.clone());
        match (choice, path) {
            (1, _) => self.shelf_command(id, Command::Open),
            (2, _) => self.shelf_command(id, Command::Reveal),
            // Another program can hold the clipboard. The user can simply try again.
            (3, Some(path)) => {
                let _ = copy(hwnd, CF_HDROP, &drop_list(&[path]));
            }
            (4, Some(path)) => {
                let _ = copy_text(hwnd, &path);
            }
            (5, _) => cell.borrow_mut().shelf_control(ShelfAction::Remove(id)),
            _ => {}
        }
        self.refresh_hover(hwnd, pointer_inside(hwnd));
        self.update_live(hwnd, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepting_files_never_lets_the_source_move_them() {
        assert_eq!(effect(DROPEFFECT_COPY | DROPEFFECT_MOVE), DROPEFFECT_COPY);
        assert_eq!(effect(DROPEFFECT_LINK | DROPEFFECT_MOVE), DROPEFFECT_LINK);
        assert_eq!(effect(DROPEFFECT_MOVE), DROPEFFECT_NONE);
    }
    #[test]
    fn an_empty_drop_never_reports_a_copy() {
        assert_eq!(
            drop_effect(DROPEFFECT_COPY | DROPEFFECT_MOVE, false),
            DROPEFFECT_NONE
        );
        assert_eq!(
            drop_effect(DROPEFFECT_COPY | DROPEFFECT_MOVE, true),
            DROPEFFECT_COPY
        );
    }

    #[test]
    fn copied_files_use_the_wide_drop_list_layout() {
        let bytes = drop_list(&["C:\\é".into()]);
        assert_eq!(bytes[..4], 20u32.to_le_bytes());
        assert_eq!(bytes[16..20], 1u32.to_le_bytes());
        assert_eq!(bytes.len(), 20 + 2 * 6);
        assert_eq!(bytes[20 + 6..28], [0xe9, 0]);
        assert_eq!(bytes[28..], [0; 4]);
        let two = drop_list(&["C:\\a".into(), "D:".into()]);
        let units: Vec<u16> = two[20..]
            .chunks(2)
            .map(|b| u16::from_le_bytes([b[0], b[1]]))
            .collect();
        assert_eq!(String::from_utf16(&units).unwrap(), "C:\\a\0D:\0\0");
    }
}
