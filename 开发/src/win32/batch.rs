use super::*;
impl App {
    pub(super) unsafe fn tag_action(&mut self, a: Act) {
        match a {
            Act::AddTags => {
                if self.view == "@trash"
                    || !self.sel.as_ref().is_some_and(|s| !s.is_empty())
                    || !self.remember()
                {
                    return;
                }
                if self.editing != 0 {
                    self.reset();
                }
                KillTimer(self.win, 85);
                self.picker.hide();
                self.tagging = true;
                set(self.rename, "");
            }
            Act::PickTag(tag) => {
                let input = read(self.rename);
                let prefix = input.rfind(char::is_whitespace).map_or("", |i| &input[..i]);
                let value = format!("{prefix} #{tag} ");
                if value.encode_utf16().count() <= 512 {
                    set(self.rename, value.trim_start());
                }
                SetFocus(self.rename);
            }
            Act::ApplyTags | Act::CancelTags => {
                if a == Act::ApplyTags {
                    let Some(ids) = &self.sel else { return };
                    if ok(self.lib.db.add_tags(ids, &read(self.rename))).is_none() {
                        SetFocus(self.rename);
                        return;
                    }
                    self.sel = None;
                    self.scroll = 0;
                    self.index();
                    self.refresh();
                }
                self.tagging = false;
                ShowWindow(self.rename, SW_HIDE);
                SetFocus(self.win);
            }
            _ => {}
        }
        redraw(self.win);
    }

    pub(super) unsafe fn tag_panel(&mut self, c: &Canvas, w: i32, h: i32) {
        self.hits.clear();
        let width = 400.min(w - 32);
        let rows = ((h - 195) / 32).clamp(1, 6);
        let height = 163 + 32 * rows;
        let x = (w - width) / 2;
        let y = (h - height) / 2;
        c.rect(x - 3, y - 2, width + 6, height + 6, 16, 0xe2e2e2);
        c.rect(x, y, width, height, 14, PAPER);
        c.text(
            x + 20,
            y + 26,
            &format!(
                "为 {} 条笔记添加标签",
                self.sel.as_ref().map_or(0, BTreeSet::len)
            ),
            5,
            INK,
        );
        c.text(
            x + 20,
            y + 51,
            "空格分隔多个标签，支持 #一级/二级，追加到文末",
            1,
            GRAY,
        );
        c.rect(x + 18, y + 69, width - 36, 36, 8, 0xebebeb);
        let first = IsWindowVisible(self.rename) == 0;
        layout::locate(self.rename, c, x + 28, y + 77, width - 56, 21, true);
        if first {
            SetFocus(self.rename);
        }
        let input = read(self.rename);
        let q = input
            .rsplit(char::is_whitespace)
            .next()
            .unwrap_or("")
            .trim_start_matches('#')
            .to_lowercase();
        let save = SaveDC(c.dc);
        IntersectClipRect(
            c.dc,
            c.k(x + 16),
            c.k(y + 110),
            c.k(x + width - 16),
            c.k(y + height - 51),
        );
        for (i, name) in self
            .tags
            .keys()
            .filter(|n| n.to_lowercase().contains(&q))
            .take(rows as usize)
            .enumerate()
        {
            let top = y + 111 + i as i32 * 32;
            let a = Act::PickTag(name.clone());
            if self.hover.as_ref() == Some(&a) {
                c.rect(x + 18, top, width - 36, 32, 7, 0xedf2ff);
            }
            c.text(x + 28, top + 16, &format!("#{name}"), 0, BLUE);
            self.hits.push(Hit(x + 18, top, width - 36, 32, a));
        }
        RestoreDC(c.dc, save);
        let bottom = y + height - 31;
        c.text(x + width - 146, bottom, "取消", 0, GRAY);
        self.hits
            .push(Hit(x + width - 158, bottom - 16, 54, 32, Act::CancelTags));
        c.rect(x + width - 96, bottom - 16, 78, 32, 8, 0x098357);
        c.text(x + width - 85, bottom, "确认添加", 0, WHITE);
        self.hits
            .push(Hit(x + width - 96, bottom - 16, 78, 32, Act::ApplyTags));
    }
}
