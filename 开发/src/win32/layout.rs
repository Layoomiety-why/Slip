use super::*;
fn card_stamp(note: &Note) -> String {
    let today = Local::now().date_naive();
    let day = match (today - note.date).num_days() {
        0 => "今天".into(),
        1 => "昨天".into(),
        _ if today.year() == note.date.year() => {
            format!("{} 月 {} 日", note.date.month(), note.date.day())
        }
        _ => note.date.to_string(),
    };
    format!(
        "{day}  {}{}",
        note.time,
        if note.pinned { "    置顶" } else { "" }
    )
}

fn action_top(y: i32, ht: i32) -> i32 {
    y + 19 + ht + 5
}
fn icon(c: &Canvas, x: i32, y: i32, i: i32, color: u32) {
    unsafe {
        match i {
            0 => {
                for a in [0, 9] {
                    for b in [0, 9] {
                        c.poly(
                            x + a,
                            y + b,
                            &[(0, 0), (6, 0), (6, 6), (0, 6), (0, 0)],
                            color,
                            false,
                        )
                    }
                }
            }
            1 => {
                c.poly(
                    x,
                    y,
                    &[(1, 1), (9, 1), (16, 8), (8, 16), (1, 9), (1, 1)],
                    color,
                    false,
                );
                c.rect(x + 4, y + 4, 3, 3, 2, color);
                c.poly(x, y, &[(0, 16), (16, 0)], color, false);
            }
            2 => {
                for line in [
                    &[(0, 3), (4, 3), (12, 13), (17, 13)][..],
                    &[(14, 10), (17, 13), (14, 16)],
                    &[(0, 13), (4, 13), (6, 10)],
                    &[(10, 6), (12, 3), (17, 3)],
                    &[(14, 0), (17, 3), (14, 6)],
                ] {
                    c.poly(x, y, line, color, false);
                }
            }
            3 => {
                c.poly(
                    x,
                    y,
                    &[(3, 4), (4, 15), (13, 15), (14, 4), (3, 4)],
                    color,
                    false,
                );
                c.poly(x, y, &[(1, 3), (16, 3)], color, false);
                c.rect(x + 6, y, 5, 2, 1, color);
            }
            4 => {
                c.poly(
                    x,
                    y,
                    &[
                        (1, 15),
                        (1, 7),
                        (8, 1),
                        (15, 7),
                        (15, 15),
                        (10, 15),
                        (10, 9),
                        (6, 9),
                        (6, 15),
                        (1, 15),
                    ],
                    color,
                    false,
                );
            }
            _ => {}
        }
    }
}
pub(super) unsafe fn locate(e: HWND, c: &Canvas, x: i32, y: i32, w: i32, h: i32, show: bool) {
    locate_pixels(e, c.k(x), c.k(y), c.k(w), c.k(h), show);
}

unsafe fn locate_pixels(e: HWND, x: i32, y: i32, w: i32, h: i32, show: bool) {
    if !show {
        if IsWindowVisible(e) != 0 {
            ShowWindow(e, SW_HIDE);
        }
        return;
    }
    let mut old: RECT = std::mem::zeroed();
    GetWindowRect(e, &mut old);
    let mut pt = POINT {
        x: old.left,
        y: old.top,
    };
    ScreenToClient(GetParent(e), &mut pt);
    if (pt.x, pt.y, old.right - old.left, old.bottom - old.top) != (x, y, w, h)
    {
        SetWindowPos(
            e,
            null_mut(),
            x,
            y,
            w,
            h,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
    if IsWindowVisible(e) == 0 {
        ShowWindow(e, SW_SHOWNOACTIVATE);
    }
}
impl App {
    unsafe fn sidebar(&mut self, c: &Canvas, w: i32, h: i32) {
        let l = (w * 194 / 10000).clamp(18, 32);
        let r = self.left - 20;
        let mut y = -self.side;
        c.text(l, y + 30, "轻笺", 2, 0x171717);
        for i in 0..3 {
            c.rect(r - 52 + i * 6, y + 28, 3, 3, 2, GRAY);
        }
        self.hits.push(Hit(r - 60, y + 14, 30, 31, Act::Library));
        c.text(l + 44, y + 31, "Slip", 5, GRAY);
        for (i, (n, cap)) in [
            (self.count as i64, "笔记"),
            (self.tags.len() as i64, "标签"),
            (self.days, "天"),
        ]
        .iter()
        .enumerate()
        {
            let x = match i {
                0 => l,
                1 => (l + r - 25) / 2,
                _ => r - c.width(&n.to_string(), 3),
            };
            c.text(x, y + 72, &n.to_string(), 3, INK);
            c.text(x, y + 96, cap, 1, GRAY);
        }
        y += 120;
        let mut tooltip = None;
        if !self.heat_hidden {
            let gap = 4;
            let sz = (r - l - gap * 15) / 16;
            let today = Local::now().date_naive();
            let mut prev = 0;
            let mut next_label = l;
            for i in 0..112 {
                let d = today - Days::new((111 - i) as _);
                let ds = d.to_string();
                let count = self.daycounts.get(&ds).copied().unwrap_or(0);
                let x = l + (r - l - sz) * (i / 7) / 15;
                let top = y + (sz + gap) * (i % 7);
                let a = Act::Go(format!("@{ds}"));
                let border =
                    i == 111 || self.view == format!("@{ds}") || self.hover.as_ref() == Some(&a);
                if self.hover.as_ref() == Some(&a) {
                    tooltip = Some((top, format!("{ds}   {count} 条")));
                }
                let b = border as i32;
                if border {
                    c.rect(x, top, sz, sz, 3, 0xaaaaaa)
                }
                c.rect(
                    x + b,
                    top + b,
                    sz - b * 2,
                    sz - b * 2,
                    3,
                    [0xeeeeee, 0xc1e8d3, 0x8ddab3, 0x3ecc88][count.min(3)],
                );
                self.hits.push(Hit(x, top, sz, sz, a));
                if i % 7 == 0 && prev != d.month() && x >= next_label && x + 40 < r - 13 {
                    prev = d.month();
                    next_label = x + 43;
                    c.text(
                        x,
                        y + 7 * (sz + gap) + 10,
                        [
                            "",
                            "一月",
                            "二月",
                            "三月",
                            "四月",
                            "五月",
                            "六月",
                            "七月",
                            "八月",
                            "九月",
                            "十月",
                            "十一月",
                            "十二月",
                        ][prev as usize],
                        1,
                        GRAY,
                    );
                }
            }
            y += 7 * (sz + gap) + 10;
        } else {
            c.text(l, y, "记录热力图", 1, GRAY);
        }
        c.poly(
            r - 13,
            y - 3,
            if self.heat_hidden {
                &[(0, 0), (5, 5), (10, 0)]
            } else {
                &[(0, 5), (5, 0), (10, 5)]
            },
            GRAY,
            false,
        );
        self.hits.push(Hit(r - 26, y - 11, 32, 24, Act::Heat));
        if let Some((top, label)) = tooltip {
            let tw = c.width(&label, 1) + 20;
            let ty = if top < 36 { top + 18 } else { top - 34 };
            c.rect(l, ty, tw, 28, 7, 0x393e47);
            c.text(l + 10, ty + 14, &label, 1, WHITE);
        }
        y += 30;
        let nav = |this: &mut Self, at: i32, k: &str, name: &str, idx: i32| {
            let a = Act::Go(k.into());
            let selected = this.view == k;
            let color = if selected { 0x087957 } else { INK };
            if selected || this.hover.as_ref() == Some(&a) {
                c.rect(
                    l - 7,
                    at,
                    r - l + 15,
                    31,
                    9,
                    if selected { 0xdcf3e9 } else { 0xeeeeee },
                )
            }
            icon(c, l, at + 7, idx, color);
            c.text(l + 28, at + 15, name, 0, color);
            this.hits.push(Hit(l - 7, at, r - l + 15, 31, a));
        };
        for (i, v, n) in [
            (0, "@all", "全部笔记"),
            (1, "@untagged", "无标签"),
            (2, "@rand", "随机漫步"),
        ] {
            nav(self, y, v, n, i);
            if v == "@untagged" {
                let num = self.untagged.to_string();
                c.text(
                    r - c.width(&num, 1) - 5,
                    y + 15,
                    &num,
                    1,
                    if self.view == v { 0x087957 } else { GRAY },
                );
            }
            y += 37;
        }
        y += 22;
        let has_pins = self.tags.keys().any(|t| self.pinned.contains(t));
        if has_pins {
            c.text(l, y, "置顶标签", 1, GRAY);
            y += 14;
        }
        for pin in [true, false] {
            if pin && !has_pins {
                continue;
            }
            if !pin {
                if has_pins {
                    y += 26;
                }
                c.text(l, y, "全部标签", 1, GRAY);
                y += 17;
            }
            for (t, count) in &self.tags {
                if pin && !self.pinned.contains(t)
                    || !pin && self.fold.iter().any(|p| t.starts_with(&format!("{p}/")))
                {
                    continue;
                }
                let depth = if pin {
                    0
                } else {
                    t.matches('/').count().min(5) as i32
                };
                let x = l + 17 + depth * 22;
                let name = if pin {
                    t
                } else {
                    t.rsplit('/').next().unwrap()
                };
                let act = Act::TagRow(t.clone(), pin);
                let menu = Act::TagMenu(t.clone(), pin);
                let on = self.view == *t;
                let hot = self.hover.as_ref() == Some(&act) || self.hover.as_ref() == Some(&menu);
                let editing = self
                    .renaming
                    .as_ref()
                    .is_some_and(|(path, p)| path == t && *p == pin);
                if editing && (y < 0 || y + 31 > h) && h >= 31 {
                    self.side = (self.side + y - y.clamp(0, h - 31)).max(0);
                    self.max_side = self.max_side.max(self.side);
                    self.layout_dirty = true;
                    return;
                }
                if y + 32 > 0 && y < h {
                    if depth > 0 {
                        c.rect(l + 7, y, 1, 32, 0, 0xe9e9e9)
                    }
                    if editing {
                        let error = self.rename_error;
                        let extra = if error.is_empty() {
                            0
                        } else {
                            c.width(error, 1) + 8
                        };
                        c.rect(x - 5, y, r - x + 13, 31, 9, 0xebebeb);
                        c.text(x + 2, y + 15, "#", 8, GRAY);
                        if extra > 0 {
                            c.text(r - extra + 8, y + 15, error, 1, 0xff5050);
                        }
                        let first = IsWindowVisible(self.rename) == 0;
                        locate(
                            self.rename,
                            c,
                            x + 28,
                            y + 5,
                            (r - x - 28 - extra).max(18),
                            21,
                            true,
                        );
                        if first {
                            SetFocus(self.rename);
                            SendMessageW(self.rename, EM_SETSEL, 0, -1);
                        }
                        y += 32;
                        continue;
                    }
                    if hot || on {
                        c.rect(
                            x - 5,
                            y,
                            r - x + 13,
                            31,
                            9,
                            if on { 0xdcf3e9 } else { 0xeeeeee },
                        );
                    }
                    let col = if on { 0x087957 } else { INK };
                    c.text(x + 2, y + 15, "#", 0, if on { col } else { GRAY });
                    let save = SaveDC(c.dc);
                    let num = count.to_string();
                    let nw = c.width(&num, 1);
                    IntersectClipRect(c.dc, 0, 0, c.k(r - (nw + 10).max(25)), c.k(h));
                    c.text(x + 28, y + 15, name, 0, col);
                    RestoreDC(c.dc, save);
                    if hot {
                        if self.hover.as_ref() == Some(&menu) {
                            c.rect(
                                r - 20,
                                y + 3,
                                25,
                                25,
                                7,
                                if on { 0xc1e8d3 } else { 0xe9e9e9 },
                            );
                        }
                        for dy in [8, 14, 20] {
                            c.rect(r - 9, y + dy, 3, 3, 2, col);
                        }
                    } else {
                        c.text(r - nw - 5, y + 15, &num, 1, if on { col } else { GRAY })
                    }
                    self.hits.push(Hit(x - 4, y, r - x + 12, 31, act));
                    self.hits.push(Hit(r - 21, y, 28, 31, menu));
                    if !pin
                        && self
                            .tags
                            .range(format!("{t}/")..)
                            .next()
                            .is_some_and(|(a, _)| a.starts_with(&format!("{t}/")))
                    {
                        let open = !self.fold.contains(t);
                        let act = Act::Fold(t.clone());
                        c.poly(
                            x - 13,
                            y + 12,
                            if open {
                                &[(0, 1), (4, 5), (8, 1)]
                            } else {
                                &[(1, 0), (5, 4), (1, 8)]
                            },
                            GRAY,
                            false,
                        );
                        self.hits.push(Hit(x - 18, y, 18, 31, act));
                    }
                }
                y += 32;
            }
        }
        y += 18;
        nav(self, y, "@trash", "回收站", 3);
        self.max_side = (y + 65 + self.side - h).max(0);
    }
    pub fn theme_progress(&self) -> f32 {
        self.theme_slide
            .map_or(1.0, |start| (start.elapsed().as_secs_f32() / 0.15).min(1.0))
    }
    unsafe fn theme_switch(&mut self, c: &Canvas, h: i32) {
        let (x, y) = (self.left - 80, h - 50);
        let t = self.theme_progress();
        let ease = t * t * (3.0 - 2.0 * t);
        let pos = if dark() { ease } else { 1.0 - ease };
        let track = if dark() { 0x424e64 } else { 0xe8e9eb };
        c.rect(x, y, 60, 28, 14, track);
        if dark() {
            c.rect(x + 8, y + 8, 12, 12, 6, 0xd0d0d0);
            c.rect(x + 12, y + 6, 11, 11, 6, track);
        } else {
            let (cx, cy) = (x + 46, y + 14);
            c.rect(cx - 3, cy - 3, 6, 6, 3, 0x767676);
            for i in 0..8 {
                let angle = i as f32 * std::f32::consts::FRAC_PI_4;
                let point = |r: f32| {
                    (
                        (angle.cos() * r).round() as i32,
                        (angle.sin() * r).round() as i32,
                    )
                };
                c.poly(cx, cy, &[point(5.5), point(7.0)], 0x767676, false);
            }
        }
        let thumb = x + 3 + (32.0 * pos).round() as i32;
        c.rect(
            thumb,
            y + 4,
            22,
            22,
            11,
            if dark() { 0x364052 } else { 0xd3d5d8 },
        );
        c.rect(thumb, y + 3, 22, 22, 11, WHITE);
        self.hits
            .push(Hit(x - 2, y - 4, 64, 36, Act::Theme(!dark())));
    }
    unsafe fn header(&mut self, c: &Canvas, right: i32) {
        let bx = if self.collapsed {
            self.left
        } else {
            self.left - 46
        };
        let hot = self.hover == Some(Act::Sidebar);
        if hot {
            c.rect(bx, 15, 30, 30, 7, 0xeaeaea);
        }
        let col = if hot { INK } else { GRAY };
        c.rect(bx + 6, 22, 19, 16, 3, col);
        c.rect(bx + 8, 24, 15, 12, 1, if hot { 0xeaeaea } else { BG });
        c.rect(bx + 12, 24, 2, 12, 0, col);
        self.hits.push(Hit(bx, 14, 30, 32, Act::Sidebar));
        let x = self.left + if self.collapsed { 39 } else { 0 };
        let box_x = right - 255;
        icon(c, x + 1, 22, 4, INK);
        self.hits.push(Hit(x, 12, 24, 36, Act::Go("@all".into())));
        let name = if self.searching && self.view == "@all" {
            "搜索".to_string()
        } else {
            match self.current_view() {
                notes::View::Tag(t) => t,
                view => view.title(),
            }
        };
        let mut t = String::new();
        let mut dx = x + 24;
        let old = SaveDC(c.dc);
        IntersectClipRect(c.dc, 0, 0, c.k(box_x - 6), c.k(60));
        for s in name.split('/') {
            c.text(dx, 30, "/", 0, 0xc7c7c7);
            dx += 14;
            c.text(dx, 30, s, 0, INK);
            let sw = c.width(s, 0);
            if !t.is_empty() {
                t.push('/')
            }
            t.push_str(s);
            if !self.view.starts_with('@') {
                self.hits.push(Hit(dx, 10, sw, 36, Act::Go(t.clone())));
            }
            dx += sw + 10;
        }
        if self.view == "@rand" && !self.searching {
            if self.count > self.notes.len() {
                if self.hover == Some(Act::Shuffle) {
                    c.rect(dx, 14, 68, 32, 8, 0xe9efff);
                }
                c.text(dx + 10, 30, "换一批", 0, BLUE);
                self.hits.push(Hit(dx, 10, 68, 40, Act::Shuffle));
            } else if !self.notes.is_empty() {
                c.text(dx, 30, "已显示全部笔记", 1, GRAY);
            }
        }
        if !self.view.starts_with('@') {
            c.poly(dx, 28, &[(0, 0), (4, 4), (8, 0)], GRAY, false);
            self.hits.push(Hit(dx - 3, 18, 20, 23, Act::Menu(0)));
        }
        RestoreDC(c.dc, old);
        c.rect(box_x, 12, 255, 36, 12, 0xe2e2e2);
        c.rect(box_x + 1, 13, 253, 34, 11, PAPER);
        c.rect(box_x + 11, 23, 12, 12, 6, GRAY);
        c.rect(box_x + 13, 25, 8, 8, 4, PAPER);
        c.poly(box_x + 21, 33, &[(0, 0), (4, 4)], GRAY, false);
        if self.searching {
            c.text(right - 29, 30, "×", 6, GRAY);
            self.hits.push(Hit(right - 36, 13, 28, 34, Act::Clear));
            c.text(x, 73, &format!("笔记（{}）", self.total), 0, GRAY);
            c.text(right - 44, 73, "筛选", 1, GRAY);
            self.hits.push(Hit(right - 57, 56, 56, 32, Act::Filter));
        }
        // Single-line EDIT draws at the top. Center the actual font in device pixels.
        let old_font = SelectObject(c.dc, self.fonts.handles[0] as _);
        let mut metrics: TEXTMETRICW = std::mem::zeroed();
        GetTextMetricsW(c.dc, &mut metrics);
        SelectObject(c.dc, old_font);
        locate_pixels(
            self.search,
            c.k(box_x + 32),
            c.k(30) - metrics.tmHeight / 2,
            c.k(if self.searching { 181 } else { 208 }),
            metrics.tmHeight,
            self.zoom.is_none() && !self.settings.open && !self.tagging,
        );
    }
    unsafe fn compose(&mut self, c: &Canvas, x: i32, y: i32, w: i32, h: i32) -> i32 {
        let s = read(self.editor);
        let ht = rich::height(self.editor, h, &s);
        // Keep the native child entirely above the owner-drawn action row.
        let mut top = action_top(y, ht);
        let mut dx = x + 16;
        let mut photo = false;
        for tail in s.split("](slip:").skip(1) {
            if let Some((id, _)) = tail.split_once(')') {
                if self.ensure_pic(id) {
                    photo = true;
                }
            }
        }
        let eh = ht + 60 + if photo { 62 } else { 0 };
        c.rect(x, y, w, eh, 12, 0xe2e2e2);
        c.rect(x + 1, y + 1, w - 2, eh - 2, 11, PAPER);
        self.editor_photo = photo;
        // The same RichEdit is reused for new notes and inline editing.
        // Keep selection painting active in both modes. Only the hint is optional.
        windows_sys::Win32::UI::Shell::SetWindowSubclass(
            self.editor,
            Some(hint_proc),
            2,
            if self.editing == 0 {
                self.fonts.handles[0] as usize
            } else {
                0
            },
        );
        let mut previous: RECT = std::mem::zeroed();
        GetClientRect(self.editor, &mut previous);
        locate(
            self.editor,
            c,
            x + 17,
            y + 19,
            w - 35,
            ht,
            self.zoom.is_none() && !self.settings.open,
        );
        // Refit the caret after growth even at the height cap. Subsequent
        // repaints must preserve the user's scroll position in long drafts.
        if previous.bottom < c.k(ht) || ht < h / 3 {
            use windows_sys::Win32::UI::Controls::{
                EM_GETFIRSTVISIBLELINE, EM_LINESCROLL, EM_SCROLLCARET,
            };
            let first = SendMessageW(self.editor, EM_GETFIRSTVISIBLELINE, 0, 0);
            if first > 0 {
                SendMessageW(self.editor, EM_LINESCROLL, 0, -first);
                SendMessageW(self.editor, EM_SCROLLCARET, 0, 0);
            }
        }
        if photo {
            for tail in s.split("](slip:").skip(1) {
                if let Some((id, _)) = tail.split_once(')') {
                    if self.pics.contains_key(id) && dx < x + w - 90 {
                        c.img(dx, top, 76, 50, self.pics.get(id));
                        self.hits.push(Hit(dx, top, 76, 50, Act::Zoom(id.into())));
                        c.rect(dx + 57, top, 19, 19, 9, INK);
                        c.text(dx + 61, top + 9, "×", 1, WHITE);
                        self.hits
                            .push(Hit(dx + 57, top, 19, 19, Act::Remove(id.into())));
                        dx += 84;
                    }
                }
            }
            top += 62;
        }
        if self.editing > 0 {
            c.text(x + w - 102, top + 13, "取消", 1, GRAY);
            self.hits.push(Hit(x + w - 108, top, 44, 27, Act::Cancel));
        }
        let ax = x + w - 55;
        c.rect(
            ax,
            top - 1,
            44,
            27,
            6,
            if self.hover == Some(Act::Save) {
                0x20ba70
            } else {
                GREEN
            },
        );
        c.poly(
            ax + 15,
            top + 5,
            &[(0, 0), (15, 7), (0, 14), (0, 8), (10, 7), (0, 6)],
            WHITE,
            true,
        );
        self.hits.push(Hit(ax, top - 1, 44, 27, Act::Save));
        eh + 10
    }

    fn photo_size(&self, id: &str, w: i32, h: i32) -> (i32, i32) {
        let (a, b) = self.pics.get(id).map_or((780, 330), |p| (p.w, p.h));
        let z = (w as f64 / a as f64)
            .min(h as f64 / b as f64)
            .min(if self.zoom.is_some() { 5. } else { 1. });
        ((a as f64 * z) as _, (b as f64 * z) as _)
    }
    unsafe fn body(
        &mut self,
        c: &Canvas,
        idx: usize,
        x: i32,
        start: i32,
        w: i32,
        draw: bool,
    ) -> i32 {
        let mut dx = 0;
        let mut y = start;
        let mut height = 24;
        let id = self.notes[idx].id;
        let mut card = selection::CardText::default();
        let range = self
            .selection
            .as_ref()
            .filter(|s| s.id == id)
            .map_or(0..0, selection::Selection::range);
        let note = &self.notes[idx];
        let mut skip = 0;
        if let Some(end) = note.header_end() {
            // Reserve room for pin, checkbox and overflow actions even outside selection mode.
            let label = card_stamp(note);
            let offset = c.width(&label, 9) + 16;
            let width: i32 = note.parts[..end]
                .iter()
                .map(|part| match part {
                    Piece::Tag(t) => c.width(&format!("#{t}"), 1) + 18,
                    Piece::Text(t, _) => c.width(t, 1),
                    _ => 0,
                })
                .sum();
            if offset + width + 64 <= w {
                skip = end + 1;
                if draw {
                    let mut left = x + offset + if self.sel.is_some() { 24 } else { 0 };
                    let top = start - 32;
                    for part in &note.parts[..end] {
                        if let Piece::Tag(t) = part {
                            let text = format!("#{t}");
                            let tw = c.width(&text, 1);
                            c.rect(left, top + 2, tw + 12, 20, 7, 0xedf2ff);
                            highlight(c, left + 6, top, &text, 1, &self.words);
                            c.text(left + 6, top + 12, &text, 1, BLUE);
                            card.run(c, left + 6, top, tw, &text, 1, &range);
                            self.hits
                                .push(Hit(left, top, tw + 12, 24, Act::Go(t.clone())));
                            left += tw + 18;
                        } else if let Piece::Text(t, _) = part {
                            let tw = c.width(t, 1);
                            card.run(c, left, top, tw, t, 1, &range);
                            left += tw;
                        }
                    }
                    card.newline();
                }
            }
        }
        let body_parts = self.notes[idx].parts[skip..].to_vec();
        for (part, piece) in body_parts.iter().enumerate() {
            match piece {
                Piece::Break => {
                    card.newline();
                    if dx > 0 {
                        dx = 0;
                        y += height + 9;
                        height = 24;
                    }
                }
                Piece::Tag(t) => {
                    let s = format!("#{t}");
                    let size = c.width(&s, 1) + 12;
                    if dx + size > w && dx > 0 {
                        dx = 0;
                        y += height;
                        height = 24;
                    }
                    if draw {
                        c.rect(x + dx, y + 3, size, 18, 8, 0xedf2ff);
                        highlight(c, x + dx + 6, y, &s, 1, &self.words);
                        c.text(x + dx + 6, y + 12, &s, 1, BLUE);
                        card.row(y, self.notes[idx].starts[skip + part]);
                        card.run(c, x + dx + 6, y, size - 12, &s, 1, &range);
                        self.hits.push(Hit(x + dx, y, size, 24, Act::Go(t.clone())));
                    }
                    dx += size;
                }
                Piece::Img(id) => {
                    if dx > 0 {
                        y += height;
                        dx = 0
                    }
                    card.newline();
                    if draw {
                        self.ensure_pic(id);
                    }
                    let (iw, ih) = self.photo_size(id, w, 240);
                    if draw && !self.pics.contains_key(id) {
                        c.text(x, y + 14, "图片无法读取", 1, GRAY);
                    }
                    if draw && self.pics.contains_key(id) {
                        c.img(x, y, iw, ih, self.pics.get(id));
                        self.hits.push(Hit(x, y, iw, ih, Act::Zoom(id.clone())))
                    }
                    y += ih + 9;
                }
                Piece::Text(s, style) => {
                    let font = [0, 5, 6, 7, 0, 10, 11, 12, 13][*style as usize];
                    let mut rest = s.as_str();
                    while !rest.is_empty() {
                        let mut fit = 0;
                        let mut sz = SIZE { cx: 0, cy: 0 };
                        let buf = wide(rest);
                        SelectObject(c.dc, c.f[font]);
                        GetTextExtentExPointW(
                            c.dc,
                            buf.as_ptr(),
                            (buf.len() - 1) as _,
                            c.k((w - dx).max(0)),
                            &mut fit,
                            null_mut(),
                            &mut sz,
                        );
                        let mut len = 0;
                        let mut chars = 0;
                        for ch in rest.chars() {
                            chars += ch.len_utf16();
                            if chars > fit as usize {
                                break;
                            }
                            len += ch.len_utf8()
                        }
                        if len == 0 && dx > 0 {
                            dx = 0;
                            y += height;
                            continue;
                        }
                        if len == 0 {
                            len = rest.chars().next().unwrap().len_utf8()
                        }
                        let run = &rest[..len];
                        let width = c.width(run, font);
                        if draw {
                            if *style == 3 {
                                c.rect(x + dx, y + 1, width, 22, 3, 0xf4f4f4)
                            }
                            highlight(c, x + dx, y, run, font, &self.words);
                            c.text(
                                x + dx,
                                y + 12,
                                run,
                                font,
                                if *style == 4 { BLUE } else { INK },
                            );
                            card.row(y, self.notes[idx].starts[skip + part] + s.len() - rest.len());
                            card.run(c, x + dx, y, width, run, font, &range);
                        }
                        dx += width;
                        rest = &rest[len..];
                        if !rest.is_empty() {
                            dx = 0;
                            y += height
                        }
                    }
                }
            }
        }
        if draw {
            self.cards.insert(id, card);
        }
        y - start + if dx > 0 { height } else { -9 }
    }
    pub unsafe fn draw(&mut self, c: &Canvas, w: i32, h: i32) {
        self.hits.clear();
        self.cards.clear();
        c.rect(0, 0, w, h, 0, BG);
        self.left = if self.collapsed {
            16
        } else {
            (w * 24 / 100).clamp(234, 380)
        };
        if !self.collapsed {
            let clip = SaveDC(c.dc);
            IntersectClipRect(c.dc, 0, 0, c.k(self.left), c.k(h - 66));
            self.sidebar(c, w, h - 66);
            RestoreDC(c.dc, clip);
            for hit in &mut self.hits {
                hit.3 = hit.3.min(h - 66 - hit.1);
            }
            self.theme_switch(c, h);
            self.gear(c, h);
        }
        let x = self.left;
        let right = w - (w * 105 / 10000).max(15);
        let cw = right - x;
        if self.layout_width != cw {
            self.heights.clear();
            self.layout_width = cw;
        }
        self.header(c, right);
        let mut start = if self.searching { 96 } else { 60 };
        let mut visible = false;
        if !self.searching
            && self.editing != 0
            && (!self.view.starts_with('@') || self.view == "@all")
        {
            c.rect(x, 60, cw, 99, 12, 0xe5e5e5);
            c.rect(x + 1, 61, cw - 2, 97, 11, PAPER);
            let draft = self
                .lib
                .db
                .draft(&format!("new:{}", self.current_view().tag()))
                .ok()
                .flatten()
                .unwrap_or_else(|| self.prefix());
            let first = draft.lines().next().unwrap_or(COMPOSE_HINT);
            c.text(
                x + 17,
                90,
                first,
                0,
                if first.starts_with('#') { BLUE } else { GRAY },
            );
            self.hits
                .push(Hit(x, 60, cw, 99, Act::Go(self.view.clone())));
            start += 109;
        }
        if let Some(ids) = &self.sel {
            let count = format!("已选 {} 条", ids.len());
            let gap = if cw < 550 { 20 } else { 32 };
            let mut xx = x + 5;
            c.text(xx, start + 14, &count, 0, INK);
            xx += c.width(&count, 0) + gap;
            for (lab, a) in [
                ("全选", Act::Batch),
                ("添加标签", Act::AddTags),
                ("导出", Act::Export),
                ("删除", Act::DeleteSelected),
                ("完成", Act::Done),
            ] {
                let delete = a == Act::DeleteSelected;
                let needs_selection = delete || a == Act::AddTags;
                if needs_selection && self.view == "@trash" {
                    continue;
                }
                let width = c.width(lab, 0);
                let disabled = needs_selection && ids.is_empty();
                c.text(
                    xx,
                    start + 14,
                    lab,
                    0,
                    if disabled {
                        GRAY
                    } else if delete {
                        0xff5050
                    } else {
                        BLUE
                    },
                );
                if !disabled {
                    self.hits.push(Hit(xx - 8, start, width + 16, 28, a));
                }
                xx += width + gap;
            }
            start += 36;
        } else if !self.searching
            && self.editing == 0
            && (!self.view.starts_with('@') || self.view == "@all")
        {
            start += self.compose(c, x, start, cw, h);
            visible = true;
        }
        if self.list.is_empty() {
            c.text(
                x + cw / 2 - 85,
                start + 65,
                if !self.searching && self.count == 0 && self.view == "@all" {
                    "写下第一条笔记，Enter 保存 · Shift + Enter 换行"
                } else if !self.searching && self.view == "@rand" {
                    "暂无可漫步的笔记"
                } else {
                    "没有符合条件的笔记"
                },
                0,
                GRAY,
            );
        }
        let state = SaveDC(c.dc);
        IntersectClipRect(c.dc, c.k(x), c.k(start), c.k(right), c.k(h));
        let mut y = start - self.scroll;
        let hit_start = self.hits.len();
        for pos in 0..self.list.len() {
            let idx = self.list[pos];
            let id = self.notes[idx].id;
            if self.editing == id {
                let top = y.clamp(
                    start,
                    (h - rich::height(self.editor, h, &read(self.editor)) - 129).max(start),
                );
                if top != y {
                    self.scroll = (self.scroll + y - top).max(0);
                    self.layout_dirty = true;
                    y = top;
                }
                y += self.compose(c, x, y, cw, h);
                visible = true;
                continue;
            }
            // Exact heights for visited cards. Estimate the unseen tail without rendering it.
            let total = if let Some(v) = self.heights.get(&id) {
                *v
            } else if y >= h + 160 {
                119
            } else {
                if self.notes[idx].has_img() {
                    for piece in self.notes[idx].parts.clone() {
                        if let Piece::Img(id) = piece {
                            self.ensure_pic(&id);
                        }
                    }
                }
                let value = self.body(c, idx, x + 16, y + 46, cw - 32, false) + 62;
                self.heights.insert(id, value);
                value
            };
            if y + total > start && y < h {
                let n = &self.notes[idx];
                let checked = self.sel.as_ref().is_some_and(|ids| ids.contains(&id));
                c.rect(x, y, cw, total, 12, if checked { GREEN } else { PAPER });
                if checked {
                    c.rect(x + 1, y + 1, cw - 2, total - 2, 11, PAPER)
                }
                let act = if self.sel.is_some() {
                    Act::Select(id)
                } else {
                    Act::Edit(id)
                };
                self.hits.push(Hit(x, y, cw, total, act));
                let mut tx = x + 16;
                if self.sel.is_some() {
                    c.rect(
                        tx,
                        y + 18,
                        15,
                        15,
                        4,
                        if checked || self.hover == Some(Act::Select(id)) {
                            GREEN
                        } else {
                            0xeeeeee
                        },
                    );
                    if checked {
                        c.poly(tx, y + 18, &[(3, 8), (6, 11), (12, 5)], WHITE, false);
                    }
                    if !checked && self.hover == Some(Act::Select(id)) {
                        c.rect(tx + 1, y + 19, 13, 13, 3, PAPER);
                    }
                    tx += 24;
                }
                c.text(tx, y + 26, &card_stamp(n), 9, GRAY);
                if n.trash {
                    c.text(right - 47, y + 26, "恢复", 1, BLUE);
                    self.hits
                        .push(Hit(right - 55, y + 10, 50, 32, Act::Restore(id)));
                } else if self.sel.is_none() {
                    for i in 0..3 {
                        c.rect(right - 30 + i * 5, y + 24, 3, 3, 2, GRAY)
                    }
                    self.hits
                        .push(Hit(right - 44, y + 9, 40, 32, Act::Menu(id)));
                }
                self.body(c, idx, x + 16, y + 46, cw - 32, true);
            }
            y += total + 10;
        }
        if self.searching && !self.more && !self.list.is_empty() {
            c.text(x + cw / 2 - 45, y + 19, "已全部加载笔记", 1, GRAY);
        }
        RestoreDC(c.dc, state);
        for hit in &mut self.hits[hit_start..] {
            if hit.1 < start {
                hit.3 -= start - hit.1;
                hit.1 = start;
            }
        }
        if !visible {
            locate(self.editor, c, 0, 0, 0, 0, false)
        }
        self.max = (y + self.scroll + 30 - h).max(if self.editing == 0 { 0 } else { self.scroll });
        if self.scroll > self.max || self.side > self.max_side {
            self.scroll = self.scroll.min(self.max);
            self.side = self.side.min(self.max_side);
            self.layout_dirty = true;
        }
        if self.max > 0 && h > start {
            let a = h - start;
            let bar = ((a * a) / (self.max + a)).max(24);
            c.rect(
                w - 9,
                start + (a - bar) * self.scroll / self.max,
                4,
                bar,
                2,
                0xe7e7e7,
            )
        }
        if self.hover == Some(Act::Sidebar) {
            let x = if self.collapsed {
                self.left
            } else {
                self.left - 112
            };
            c.rect(x, 47, 136, 28, 6, 0x393e47);
            c.text(
                x + 9,
                61,
                if self.collapsed {
                    "展开侧栏   Ctrl+\\"
                } else {
                    "隐藏侧栏   Ctrl+\\"
                },
                1,
                WHITE,
            );
        }
        if self.tagging {
            self.tag_panel(c, w, h);
        }
        if self.settings.open {
            self.about(c, w, h);
        }
        if let Some(id) = self.zoom.clone().as_ref() {
            self.ensure_pic(id);
            let (iw, ih) = self.photo_size(id, w - 90, h - 110);
            c.rect(0, 0, w, h, 0, 0x222426);
            c.img((w - iw) / 2, (h - ih) / 2, iw, ih, self.pics.get(id));
            c.text(w - 36, 25, "×", 6, WHITE);
        }
    }
}

unsafe fn highlight(c: &Canvas, x: i32, y: i32, s: &str, font: usize, words: &[String]) {
    if words.is_empty() {
        return;
    }
    let lower = s.to_ascii_lowercase();
    for word in words {
        for (i, t) in lower.match_indices(word.as_str()) {
            let a = c.width(&s[..i], font);
            let b = c.width(&s[..i + t.len()], font);
            c.rect(x + a, y + 3, b - a, 18, 1, 0xf7e4ac);
        }
    }
}
