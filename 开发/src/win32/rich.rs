use super::*;
use pulldown_cmark::{Event, Tag, TagEnd};
use windows::{
    core::{IUnknown, Interface},
    Win32::UI::Controls::RichEdit::*,
};

pub unsafe fn load() {
    static LIB: std::sync::Once = std::sync::Once::new();
    LIB.call_once(|| {
        assert!(!windows_sys::Win32::System::LibraryLoader::LoadLibraryW(
            wide("msftedit.dll").as_ptr()
        )
        .is_null())
    });
}
pub unsafe fn defaults(e: HWND) {
    // Set the actual insertion format as well as the document default.
    // RichEdit can otherwise choose a separate Latin keyboard font.
    let mut fmt = CHARFORMATW {
        cbSize: std::mem::size_of::<CHARFORMATW>() as _,
        dwMask: CFM_FACE | CFM_SIZE | CFM_COLOR,
        yHeight: BODY_SIZE * 15,
        crTextColor: windows::Win32::Foundation::COLORREF(rgb(INK)),
        ..Default::default()
    };
    let face = wide(BODY_FACE);
    fmt.szFaceName[..face.len()].copy_from_slice(&face);
    let ptr = &fmt as *const _ as isize;
    SendMessageW(e, EM_SETCHARFORMAT, SCF_DEFAULT as _, ptr);
    if GetWindowTextLengthW(e) == 0 {
        SendMessageW(
            e,
            EM_SETCHARFORMAT,
            (SCF_SELECTION | SCF_NOKBUPDATE) as _,
            ptr,
        );
    }
}
pub unsafe fn init(e: HWND) {
    // Keep automatic glyph fallback, but don't switch Latin input to a
    // second font when a CJK keyboard is active.
    let flags = SendMessageW(e, EM_GETLANGOPTIONS, 0, 0);
    SendMessageW(e, EM_SETLANGOPTIONS, 0, flags & !(IMF_DUALFONT as isize));
    let opaque = SES_EX_NOACETATESELECTION;
    SendMessageW(e, EM_SETEDITSTYLEEX, opaque as _, opaque as _);
    defaults(e);
    SendMessageW(e, EM_SETEVENTMASK, 0, ENM_CHANGE as _);
    background(e);
}
pub unsafe fn background(e: HWND) {
    SendMessageW(e, EM_SETBKGNDCOLOR, 0, rgb(PAPER) as _);
}
pub unsafe fn document(e: HWND) -> Option<ITextDocument> {
    let mut ole: Option<IUnknown> = None;
    SendMessageW(e, EM_GETOLEINTERFACE, 0, &mut ole as *mut _ as _);
    ole?.cast().ok()
}
pub unsafe fn height(e: HWND, h: i32, s: &str) -> i32 {
    let lines = SendMessageW(e, EM_GETLINECOUNT, 0, 0) as i32;
    let paragraphs = s.matches('\n').count() as i32;
    (lines * 29 + paragraphs * 5 + 10).clamp(52, (h / 3).max(52))
}
pub unsafe fn style(e: HWND) {
    if input::composing(e) {
        return;
    }
    let Some(doc) = document(e) else { return };
    let s = read(e);
    let mask = SendMessageW(e, EM_SETEVENTMASK, 0, 0);
    let frozen = doc.Freeze().is_ok();
    let suspended = doc.Undo(tomSuspend.0).is_ok();
    let _ = apply(&doc, &s);
    if suspended {
        let _ = doc.Undo(tomResume.0);
    }
    if frozen {
        let _ = doc.Unfreeze();
    }
    SendMessageW(e, EM_SETEVENTMASK, 0, mask);
}
unsafe fn apply(doc: &ITextDocument, s: &str) -> windows::core::Result<()> {
    let all = doc.Range(0, s.encode_utf16().count() as i32)?;
    let font = all.GetFont()?;
    let name = windows::core::BSTR::from(BODY_FACE);
    if font.GetName()? != name {
        font.SetName(&name)?;
    }
    if font.GetSize()? != BODY_SIZE as f32 * 0.75 {
        font.SetSize(BODY_SIZE as f32 * 0.75)?;
    }
    let para = all.GetPara()?;
    para.SetLineSpacing(tomLineSpaceMultiple.0, 1.25)?;
    para.SetSpaceAfter(3.75)?;
    let mut skip = 0;
    let (mut byte, mut pos) = (0, 0);
    for (ev, r) in notes::markdown(s).into_offset_iter() {
        match ev {
            Event::Start(Tag::CodeBlock(_) | Tag::Link { .. } | Tag::Image { .. }) => skip += 1,
            Event::End(TagEnd::CodeBlock | TagEnd::Link | TagEnd::Image) => skip -= 1,
            Event::Text(_) if skip == 0 && r.start >= byte => {
                let mut offset = r.start;
                for (t, tag) in notes::chunks(&s[r]) {
                    if tag {
                        let start = pos + s[byte..offset].encode_utf16().count() as i32;
                        if start > pos {
                            color(doc, pos, start, INK)?;
                        }
                        pos = start + t.encode_utf16().count() as i32;
                        color(doc, start, pos, BLUE)?;
                        byte = offset + t.len();
                    }
                    offset += t.len();
                }
            }
            _ => {}
        }
    }
    let end = pos + s[byte..].encode_utf16().count() as i32;
    if end > pos || s.is_empty() {
        color(doc, pos, end, INK)?;
    }
    Ok(())
}
unsafe fn color(doc: &ITextDocument, a: i32, b: i32, c: u32) -> windows::core::Result<()> {
    let f = doc.Range(a, b)?.GetFont()?;
    if f.GetForeColor()? != rgb(c) as i32 {
        f.SetForeColor(rgb(c) as i32)?;
    }
    Ok(())
}

// CreateCaret XORs its bitmap with the editor background. The bitmap must
// remain alive until the caret is replaced. Keep one per UI thread.
#[derive(Default)]
struct CaretBitmap {
    image: HBITMAP,
    color: u32,
    width: i32,
    height: i32,
}
impl Drop for CaretBitmap {
    fn drop(&mut self) {
        if !self.image.is_null() {
            unsafe {
                DeleteObject(self.image);
            }
        }
    }
}
thread_local! {static CARET:RefCell<CaretBitmap>=RefCell::new(CaretBitmap::default());}
impl CaretBitmap {
    unsafe fn make(e: HWND, width: i32, height: i32, color: u32) -> Self {
        let dc = GetDC(e);
        let mem = CreateCompatibleDC(dc);
        let image = CreateCompatibleBitmap(dc, width, height);
        let old = SelectObject(mem, image);
        SetDCBrushColor(mem, color);
        FillRect(
            mem,
            &RECT {
                left: 0,
                top: 0,
                right: width,
                bottom: height,
            },
            GetStockObject(DC_BRUSH) as _,
        );
        SelectObject(mem, old);
        DeleteDC(mem);
        ReleaseDC(e, dc);
        Self {
            image,
            color,
            width,
            height,
        }
    }
}
// RichEdit may include leading in the caret, or recreate it at native height.
// Anchor both the hint and the caret to the line, never to the last adjusted caret.
pub unsafe fn first_center(e: HWND) -> i32 {
    px(13, GetDpiForWindow(e) as _)
}
pub unsafe fn fit_caret(e: HWND) {
    if GetFocus() != e || input::composing(e) {
        return;
    }
    let mut info = GUITHREADINFO {
        cbSize: std::mem::size_of::<GUITHREADINFO>() as _,
        ..std::mem::zeroed()
    };
    if GetGUIThreadInfo(GetWindowThreadProcessId(e, null_mut()), &mut info) == 0
        || info.hwndCaret != e
        || info.flags & GUI_CARETBLINKING == 0
    {
        return;
    }
    let mut sel = CHARRANGE::default();
    SendMessageW(e, EM_EXGETSEL, 0, &mut sel as *mut _ as _);
    if sel.cpMin != sel.cpMax {
        return;
    }
    let mut pt = POINT { x: 0, y: 0 };
    // EM_POSFROMCHAR for RichEdit 3.0+ takes a POINTL and a UTF-16 offset.
    SendMessageW(e, WM_USER + 38, &mut pt as *mut _ as _, sel.cpMin as _);
    let r = info.rcCaret;
    let dpi = GetDpiForWindow(e) as i32;
    let (width, height) = (px(2, dpi), px(19, dpi));
    let top = pt.y + first_center(e) - height / 2;
    let color = rgb(PAPER) ^ rgb(0x00c977);
    CARET.with(|cache| {
        let mut bitmap = cache.borrow_mut();
        let changed = (bitmap.width, bitmap.height, bitmap.color) != (width, height, color);
        if changed || r.bottom - r.top != height || r.right - r.left != width {
            let next = changed.then(|| CaretBitmap::make(e, width, height, color));
            let handle = next.as_ref().unwrap_or(&bitmap).image;
            if !handle.is_null() && CreateCaret(e, handle, width, height) != 0 {
                if let Some(new) = next {
                    *bitmap = new;
                }
                SetCaretPos(r.left, top);
                ShowCaret(e);
            }
        } else if r.top != top {
            SetCaretPos(r.left, top);
        }
    });
}

// Keep RichEdit responsible for shaping, wrapping and selection boundaries.
pub unsafe fn paint_selection(e: HWND) -> bool {
    use windows_sys::Win32::UI::Controls::{EM_GETFIRSTVISIBLELINE, EM_LINEINDEX};
    if GetFocus() != e || input::composing(e) {
        return false;
    }
    let mut sel = CHARRANGE::default();
    SendMessageW(e, EM_EXGETSEL, 0, &mut sel as *mut _ as _);
    if sel.cpMin == sel.cpMax {
        return false;
    }

    // Leave custom system palettes (including high contrast) intact.
    let blue = GetSysColor(COLOR_HIGHLIGHT).swap_bytes() >> 8;
    if blue != 0x0078d7 || GetSysColor(COLOR_HIGHLIGHTTEXT) != WHITE {
        return false;
    }
    let mut r = std::mem::zeroed();
    GetClientRect(e, &mut r);
    let (w, h) = (r.right, r.bottom);
    if w <= 0 || h <= 0 {
        return false;
    }
    let mem = CreateCompatibleDC(null_mut());
    if mem.is_null() {
        return false;
    }
    let mut bits = null_mut();
    let bmp = CreateDIBSection(mem, &header(w, h), DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    if bmp.is_null() {
        DeleteDC(mem);
        return false;
    }
    let old = SelectObject(mem, bmp);
    let mut ps = std::mem::zeroed();
    let dc = BeginPaint(e, &mut ps);
    SendMessageW(e, WM_PRINTCLIENT, mem as _, PRF_CLIENT as _);
    GdiFlush();
    let pixels = std::slice::from_raw_parts_mut(bits.cast::<u32>(), w as usize * h as usize);
    let paper = rgb(PAPER).swap_bytes() >> 8;
    let height = px(25, GetDpiForWindow(e) as _);

    // Visual lines include soft wraps. Stop at the next line even when
    // paragraph spacing differs, and keep the origin of a clipped first line.
    let line_top = |line: isize| {
        let index = SendMessageW(e, EM_LINEINDEX, line as _, 0);
        if index < 0 {
            return h;
        }
        let mut pt = POINT { x: 0, y: 0 };
        SendMessageW(e, WM_USER + 38, &mut pt as *mut _ as _, index);
        pt.y.min(h)
    };
    let mut line = SendMessageW(e, EM_GETFIRSTVISIBLELINE, 0, 0).max(0);
    let mut top = line_top(line);
    while top < h {
        line += 1;
        let bottom = line_top(line);
        if bottom <= top {
            break;
        }
        for y in top.max(0)..bottom {
            let color = if y - top < height { 0x3367d1 } else { paper };
            let start = y as usize * w as usize;
            for pixel in &mut pixels[start..start + w as usize] {
                if *pixel & WHITE == blue {
                    *pixel = color;
                }
            }
        }
        top = bottom;
    }
    BitBlt(dc, 0, 0, w, h, mem, 0, 0, SRCCOPY);
    EndPaint(e, &ps);
    SelectObject(mem, old);
    DeleteDC(mem);
    DeleteObject(bmp);
    true
}

// Route by screen coordinates, not focus. RichEdit without a vertical
// scrollbar ignores WM_MOUSEWHEEL, so scroll its visual lines explicitly.
pub unsafe fn wheel(e: HWND, pos: LPARAM, delta: i32, remainder: &mut i32) -> bool {
    use windows_sys::Win32::UI::Controls::{EM_GETFIRSTVISIBLELINE, EM_LINEINDEX, EM_LINESCROLL};
    let mut rect: RECT = std::mem::zeroed();
    let cursor = POINT {
        x: pos as i16 as i32,
        y: (pos >> 16) as i16 as i32,
    };
    if IsWindowVisible(e) == 0 || GetWindowRect(e, &mut rect) == 0 || PtInRect(&rect, cursor) == 0 {
        return false;
    }
    let last = SendMessageW(
        e,
        EM_LINEINDEX,
        (SendMessageW(e, EM_GETLINECOUNT, 0, 0) - 1) as _,
        0,
    );
    let at_bottom = || {
        let mut pt = POINT { x: 0, y: 0 };
        SendMessageW(e, WM_USER + 38, &mut pt as *mut _ as _, last);
        pt.y + 2 * first_center(e) <= rect.bottom - rect.top
    };
    if SendMessageW(e, EM_GETFIRSTVISIBLELINE, 0, 0) == 0 && at_bottom() {
        return false;
    }
    *remainder -= delta * 3;
    let lines = *remainder / 120;
    *remainder %= 120;
    for _ in 0..lines.abs() {
        if lines > 0 && at_bottom() {
            break;
        }
        if SendMessageW(e, EM_LINESCROLL, 0, lines.signum() as _) == 0 {
            break;
        }
    }
    fit_caret(e);
    true
}
