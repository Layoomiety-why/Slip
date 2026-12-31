use super::*;
#[derive(Default)]
pub struct Picker {
    pub hwnd: HWND,
    pub rows: Vec<String>,
    pub pos: usize,
    first: usize,
    start: usize,
    end: usize,
    pub recent: Vec<String>,
}
pub fn token(buf: &[u16], cursor: usize) -> Option<(usize, usize, String)> {
    let before = String::from_utf16_lossy(&buf[..cursor]);
    let (lead, q) = before.rsplit_once('#')?;
    if !lead.is_empty()
        && !lead.ends_with(|c: char| c.is_whitespace() || "（(，。、！？".contains(c))
    {
        return None;
    }
    if !q.chars().all(notes::word) || lead.matches(char::from(96)).count() % 2 == 1 {
        return None;
    }
    let tail = String::from_utf16_lossy(&buf[cursor..]);
    let more = tail
        .chars()
        .take_while(|c| notes::word(*c))
        .map(char::len_utf16)
        .sum::<usize>();
    Some((cursor - q.encode_utf16().count(), cursor + more, q.into()))
}
impl Picker {
    pub unsafe fn hide(&mut self) {
        self.rows.clear();
        if !self.hwnd.is_null() {
            ShowWindow(self.hwnd, SW_HIDE);
        }
    }
    pub unsafe fn step(&mut self, n: i32) {
        self.pos =
            (self.pos as i32 + n).clamp(0, self.rows.len().saturating_sub(1) as i32) as usize;
        self.first = self.first.min(self.pos).max(self.pos.saturating_sub(6));
        redraw(self.hwnd)
    }
    pub unsafe fn paint(&self, c: &Canvas) {
        let h = self.rows.len().min(7) as i32 * 34 + 12;
        c.rect(0, 0, 220, h, 13, 0xe6e6e6);
        c.rect(1, 1, 218, h - 2, 12, PAPER);
        for (i, t) in self.rows.iter().enumerate().skip(self.first).take(7) {
            let y = 6 + (i - self.first) as i32 * 34;
            if i == self.pos {
                c.rect(6, y, 208, 34, 8, 0xebebeb);
            }
            let mut text = t.clone();
            if c.width(t, 0) > 184 {
                while !text.is_empty() && c.width(&text, 0) > 166 {
                    text.pop();
                }
                text.push('…');
            }
            c.text(17, y + 17, &text, 0, INK);
        }
    }
}
impl App {
    pub unsafe fn accept_tag(&mut self) {
        let p = &mut self.picker;
        if let Some(t) = p.rows.get(p.pos) {
            input::replace(self.editor, p.start, p.end, &format!("{t} "));
            rich::style(self.editor);
            SetTimer(self.win, 81, 400, None);
        }
        p.hide();
        redraw(self.win)
    }
    pub unsafe fn suggest(&mut self) {
        let p = &mut self.picker;
        p.hide();
        if GetFocus() != self.editor || input::composing(self.editor) {
            return;
        }
        let (buf, a, b) = input::range(self.editor);
        if a != b {
            return;
        }
        let Some((start, end, q)) = token(&buf, a) else {
            return;
        };
        let q = q.to_lowercase();
        p.rows = self
            .tags
            .keys()
            .filter(|t| t.to_lowercase().contains(&q))
            .cloned()
            .collect();
        if p.rows.is_empty() {
            return;
        }
        p.rows.sort_by_cached_key(|t| {
            let s = t.to_lowercase();
            (
                s != q,
                !s.starts_with(&q),
                p.recent.iter().position(|v| v == t).unwrap_or(usize::MAX),
                std::cmp::Reverse(self.tags[t]),
            )
        });
        p.start = start;
        p.end = end;
        p.first = 0;
        p.pos = 0;
        let d = self.fonts.dpi;
        if p.hwnd.is_null() {
            let class = wide("SlipTagChoices");
            let m = GetModuleHandleW(null());
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(popup),
                hInstance: m,
                lpszClassName: class.as_ptr(),
                hCursor: LoadCursorW(null_mut(), IDC_HAND),
                style: CS_DROPSHADOW,
                ..std::mem::zeroed()
            });
            p.hwnd = CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                class.as_ptr(),
                null(),
                WS_POPUP,
                0,
                0,
                0,
                0,
                self.win,
                null_mut(),
                m,
                null(),
            );
            if p.hwnd.is_null() {
                p.hide();
                return;
            }
        }
        let mut pt = POINT { x: 0, y: 0 };
        GetCaretPos(&mut pt);
        ClientToScreen(self.editor, &mut pt);
        let mut r = std::mem::zeroed();
        GetWindowRect(self.win, &mut r);
        let w = px(220, d);
        let h = px(12 + 34 * p.rows.len().min(7) as i32, d);
        let x = pt.x.min(r.right - w - 10).max(r.left);
        let y = if pt.y + px(24, d) + h > r.bottom {
            pt.y - h - px(5, d)
        } else {
            pt.y + px(24, d)
        };
        let radius = px(26, d);
        SetWindowRgn(
            p.hwnd,
            CreateRoundRectRgn(0, 0, w + 1, h + 1, radius, radius),
            0,
        );
        SetWindowPos(
            p.hwnd,
            HWND_TOP,
            x,
            y,
            w,
            h,
            SWP_SHOWWINDOW | SWP_NOACTIVATE,
        );
        redraw(p.hwnd)
    }
}
unsafe extern "system" fn popup(w: HWND, msg: u32, a: usize, b: isize) -> isize {
    if msg == WM_MOUSEACTIVATE {
        return MA_NOACTIVATE as _;
    }
    if msg == WM_ERASEBKGND {
        return 1;
    }
    if matches!(msg, WM_PAINT | WM_MOUSEMOVE | WM_LBUTTONDOWN) {
        UI.with(|cell| {
            let Ok(mut state) = cell.try_borrow_mut() else {
                return;
            };
            let Some(u) = state.as_mut() else { return };
            let d = u.fonts.dpi;
            let p = &mut u.picker;
            if msg == WM_PAINT {
                let mut ps = std::mem::zeroed();
                let dc = BeginPaint(w, &mut ps);
                SetBkMode(dc, TRANSPARENT as _);
                p.paint(&Canvas {
                    dc,
                    d,
                    f: u.fonts.handles.clone(),
                });
                EndPaint(w, &ps);
            } else {
                let y = dip((b >> 16) as i16 as i32, d) - 6;
                if y < 0 {
                    return;
                }
                let i = p.first + (y / 34) as usize;
                if i >= p.rows.len() {
                    return;
                }
                if i != p.pos {
                    p.pos = i;
                    redraw(w)
                }
                if msg == WM_LBUTTONDOWN {
                    u.accept_tag()
                }
            }
        });
        return 0;
    }
    DefWindowProcW(w, msg, a, b)
}
