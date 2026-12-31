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
    (lines * 26 + paragraphs * 5 + 10).clamp(52, (h / 3).max(52))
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

// Keep the system caret and its blink settings. RichEdit sometimes includes
// paragraph leading in its caret rectangle, especially after loading a card.
pub unsafe fn fit_caret(e: HWND) {
    if GetFocus() != e {
        return;
    }
    let mut info = GUITHREADINFO {
        cbSize: std::mem::size_of::<GUITHREADINFO>() as _,
        ..std::mem::zeroed()
    };
    if GetGUIThreadInfo(0, &mut info) == 0
        || info.hwndCaret != e
        || info.flags & GUI_CARETBLINKING == 0
    {
        return;
    }
    let r = info.rcCaret;
    let height = px(14, GetDpiForWindow(e) as _);
    let extra = r.bottom - r.top - height;
    if extra > 1
        && !input::composing(e)
        && CreateCaret(e, null_mut(), (r.right - r.left).max(1), height) != 0
    {
        SetCaretPos(r.left, r.top + extra / 2);
        ShowCaret(e);
    }
}
