use super::*;
use windows_sys::Win32::UI::{Controls::EM_GETSEL, Input::Ime::*};
pub unsafe fn composing(e: HWND) -> bool {
    let h = ImmGetContext(e);
    if h.is_null() {
        return false;
    }
    let active = ImmGetCompositionStringW(h, GCS_COMPSTR, null_mut(), 0) > 0;
    ImmReleaseContext(e, h);
    active
}
pub unsafe fn range(e: HWND) -> (Vec<u16>, usize, usize) {
    // RichEdit counts each paragraph break as one UTF-16 position.
    let buf: Vec<_> = read(e).encode_utf16().collect();
    let (mut a, mut b) = (0u32, 0u32);
    SendMessageW(e, EM_GETSEL, &mut a as *mut _ as _, &mut b as *mut _ as _);
    let len = buf.len();
    (buf, (a as usize).min(len), (b as usize).min(len))
}
pub unsafe fn replace(e: HWND, a: usize, b: usize, t: &str) {
    SendMessageW(e, EM_SETSEL, a, b as _);
    SendMessageW(e, EM_REPLACESEL, 1, wide(t).as_ptr() as _);
}
pub unsafe fn format_key(e: HWND, k: u16, shift: bool) -> bool {
    let (mark, line) = match (k, shift) {
        (VK_B, false) => ("**", false),
        (VK_I, false) => ("*", false),
        (VK_X, true) => ("~~", false),
        (VK_0, false) => ("", true),
        (VK_1, false) => ("# ", true),
        (VK_2, false) => ("## ", true),
        (VK_3, false) => ("### ", true),
        (VK_7, true) => ("1. ", true),
        (VK_8, true) => ("- ", true),
        (VK_9, true) => ("> ", true),
        _ => return false,
    };
    let (buf, mut a, mut b) = range(e);
    if line {
        let start = buf[..a].iter().rposition(|v| *v == 10).map_or(0, |i| i + 1);
        let end = buf[b..]
            .iter()
            .position(|v| *v == 10)
            .map_or(buf.len(), |i| b + i);
        let s = String::from_utf16_lossy(&buf[start..end]);
        let remove = s.split("\n").enumerate().all(|(i, t)| {
            if mark == "1. " {
                t.starts_with(&format!("{}. ", i + 1))
            } else {
                t.starts_with(mark)
            }
        });
        let new = s
            .split("\n")
            .enumerate()
            .map(|(i, t)| {
                let old = ["### ", "## ", "# ", "- ", "> "]
                    .into_iter()
                    .find(|m| t.starts_with(m))
                    .unwrap_or_else(|| {
                        t.split_once(". ")
                            .filter(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
                            .map_or("", |(n, _)| &t[..n.len() + 2])
                    });
                let prefix = if remove {
                    String::new()
                } else if mark == "1. " {
                    format!("{}. ", i + 1)
                } else {
                    mark.into()
                };
                prefix + &t[old.len()..]
            })
            .collect::<Vec<_>>()
            .join("\n");
        replace(e, start, end, &new);
        let last = start + new.encode_utf16().count();
        if a != b {
            SendMessageW(e, EM_SETSEL, start, last as _);
        } else {
            let caret = last.saturating_sub(end - b).max(start);
            SendMessageW(e, EM_SETSEL, caret, caret as _);
        }
    } else {
        let m: Vec<_> = mark.encode_utf16().collect();
        let n = m.len();
        let around = buf[..a].ends_with(&m) && buf[b..].starts_with(&m);
        let inside = b - a >= 2 * n && buf[a..b].starts_with(&m) && buf[a..b].ends_with(&m);
        if inside && !around {
            a += n;
            b -= n;
        }
        let body = String::from_utf16_lossy(&buf[a..b]);
        if around || inside {
            replace(e, a - n, b + n, &body);
            a -= n;
            b -= n;
        } else {
            replace(e, a, b, &format!("{mark}{body}{mark}"));
            a += n;
            b += n;
        }
        SendMessageW(e, EM_SETSEL, a, b as _);
    }
    true
}
