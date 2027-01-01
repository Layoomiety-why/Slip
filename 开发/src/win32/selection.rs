use super::*;
use std::ops::Range;

// Byte offsets refer to rendered text. A soft wrap adds no characters.
struct Run {
    x: i32,
    y: i32,
    width: i32,
    font: usize,
    bytes: Range<usize>,
}

#[derive(Default)]
pub(super) struct CardText {
    text: String,
    runs: Vec<Run>,
    rows: Vec<(i32, usize)>,
}

impl CardText {
    pub fn row(&mut self, y: i32, start: usize) {
        if self.rows.last().map(|r| r.0) != Some(y) {
            self.rows.push((y, start));
        }
    }

    pub fn edit_end(&self, body: &str, y: i32) -> Option<usize> {
        let (i, &(_, start)) = self.rows.iter().enumerate()
            .min_by_key(|(_, (top, _))| (y - top - 12).abs())?;
        let tail = body.get(start..)?;
        let end = start + tail.find('\n').unwrap_or(tail.len());
        // A soft wrap ends at the start of the next visible row.
        Some(self.rows.get(i + 1).map_or(end, |&(_, next)| next.min(end)))
    }

    pub fn newline(&mut self) {
        if !self.text.is_empty() && !self.text.ends_with('\n') {
            self.text.push_str("\r\n");
        }
    }

    pub unsafe fn run(
        &mut self,
        c: &Canvas,
        x: i32,
        y: i32,
        width: i32,
        s: &str,
        font: usize,
        selected: &Range<usize>,
    ) {
        let start = self.text.len();
        self.text.push_str(s);
        let end = self.text.len();
        self.runs.push(Run {
            x,
            y,
            width,
            font,
            bytes: start..end,
        });
        let a = selected.start.max(start);
        let b = selected.end.min(end);
        if a >= b {
            return;
        }
        let left = x + c.width(&s[..a - start], font);
        let right = x + c.width(&s[..b - start], font);
        let saved = SaveDC(c.dc);
        IntersectClipRect(c.dc, c.k(left), c.k(y), c.k(right), c.k(y + 25));
        c.rect(left, y, right - left, 25, 0, 0x3367d1);
        // Redraw the entire run under the clip to preserve glyph positions.
        c.text(x, y + 12, s, font, WHITE);
        RestoreDC(c.dc, saved);
    }

    unsafe fn offset(&self, app: &App, x: i32, y: i32, starting: bool) -> Option<usize> {
        let run = self.runs.iter().min_by_key(|r| {
            let dy = (y - r.y - 12).abs();
            let dx = (r.x - x).max(x - r.x - r.width).max(0);
            (dy, dx)
        })?;
        if starting
            && (!(run.y..run.y + 25).contains(&y)
                || !(run.x - 3..=run.x + run.width + 3).contains(&x))
        {
            return None;
        }
        if y < run.y - 4 || x <= run.x && y < run.y + 28 {
            return Some(run.bytes.start);
        }
        if y >= run.y + 28 || x >= run.x + run.width {
            return Some(run.bytes.end);
        }
        let s = &self.text[run.bytes.clone()];
        let units = wide(s);
        let mut widths = vec![0; units.len()];
        let mut size = SIZE { cx: 0, cy: 0 };
        let dc = GetDC(app.win);
        let old = SelectObject(dc, app.fonts.handles[run.font]);
        let ok = GetTextExtentExPointW(
            dc,
            units.as_ptr(),
            (units.len() - 1) as _,
            i32::MAX,
            null_mut(),
            widths.as_mut_ptr(),
            &mut size,
        );
        SelectObject(dc, old);
        ReleaseDC(app.win, dc);
        if ok == 0 {
            return None;
        }
        let target = px(x - run.x, app.fonts.dpi);
        let (mut i, mut previous) = (0, 0);
        for (byte, ch) in s.char_indices() {
            i += ch.len_utf16();
            let next = widths[i - 1];
            if target * 2 < previous + next {
                return Some(run.bytes.start + byte);
            }
            previous = next;
        }
        Some(run.bytes.end)
    }
}

pub(super) struct Selection {
    pub id: usize,
    anchor: usize,
    end: usize,
    pub dragging: bool,
}
impl Selection {
    pub fn range(&self) -> Range<usize> {
        self.anchor.min(self.end)..self.anchor.max(self.end)
    }
}

impl App {
    pub unsafe fn clear_selection(&mut self) {
        if let Some(s) = self.selection.take() {
            if s.dragging && GetCapture() == self.win {
                ReleaseCapture();
            }
            redraw(self.win);
        }
    }

    pub unsafe fn start_selection(&mut self, x: i32, y: i32) {
        self.clear_selection();
        if self.sel.is_some() || self.zoom.is_some() || self.settings.open {
            return;
        }
        let id = match self.hit(x, y) {
            Some(Act::Edit(id)) => id,
            Some(Act::Go(_)) => {
                let Some(&Hit(_, _, _, _, Act::Edit(id))) =
                    self.hits.iter().rev().find(|Hit(l, t, w, h, a)| {
                        matches!(a, Act::Edit(_)) && x >= *l && y >= *t && x < l + w && y < t + h
                    })
                else {
                    return;
                };
                id
            }
            _ => return,
        };
        let Some(anchor) = self
            .cards
            .get(&id)
            .and_then(|card| card.offset(self, x, y, true))
        else {
            return;
        };
        self.selection = Some(Selection {
            id,
            anchor,
            end: anchor,
            dragging: true,
        });
        SetCapture(self.win);
    }

    pub unsafe fn drag_selection(&mut self, x: i32, y: i32, finish: bool) -> bool {
        let Some(s) = self.selection.as_ref().filter(|s| s.dragging) else {
            return false;
        };
        let end = self
            .cards
            .get(&s.id)
            .and_then(|card| card.offset(self, x, y, false))
            .unwrap_or(s.end);
        let s = self.selection.as_mut().unwrap();
        if end != s.end {
            s.end = end;
            redraw(self.win);
        }
        if finish {
            s.dragging = false;
            if GetCapture() == self.win {
                ReleaseCapture();
            }
            if s.anchor == end {
                self.selection = None;
                return false;
            }
            SetFocus(self.win);
        }
        true
    }

    pub fn selected_text(&self) -> Option<&str> {
        let s = self.selection.as_ref()?;
        self.cards
            .get(&s.id)?
            .text
            .get(s.range())
            .filter(|t| !t.is_empty())
    }
}
