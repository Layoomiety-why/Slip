use super::*;
use crate::notes::{Query, View};
use anyhow::{ensure, Result};
use chrono::TimeZone;
use std::path::{Path, PathBuf};
pub struct Library {
    pub db: storage::Store,
    pub dir: PathBuf,
    _lock: std::fs::File,
}
impl Library {
    pub fn open(dir: &Path) -> Result<Self> {
        std::fs::create_dir_all(dir)?;
        let lock = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(dir.join("slip.lock"))?;
        lock.try_lock()?;
        Ok(Self {
            db: storage::Store::open(dir)?,
            dir: dir.to_owned(),
            _lock: lock,
        })
    }
}
pub fn alert(text: impl ToString) {
    rfd::MessageDialog::new()
        .set_title("轻笺")
        .set_description(text.to_string())
        .show();
}
pub fn ok<T>(r: Result<T>) -> Option<T> {
    match r {
        Ok(x) => Some(x),
        Err(e) => {
            alert(e);
            None
        }
    }
}
pub fn stamp(ms: i64) -> String {
    Local
        .timestamp_millis_opt(ms)
        .single()
        .map(|d| d.format("%Y-%m-%d %H:%M").to_string())
        .unwrap_or_default()
}
// Older tag pages inserted a blank line after a single prefilled tag.
// Only adapt the editor text. Never migrate the database on open.
pub fn editor_text(raw: &str) -> std::borrow::Cow<'_, str> {
    if let Some((first, rest)) = raw.split_once("\n\n") {
        if !rest.starts_with('\n') && matches!(notes::chunks(first).as_slice(), [(_, true)]) {
            return format!("{first}\n{rest}").into();
        }
    }
    raw.into()
}
// RichEdit counts UTF-16 units and one character per paragraph break.
pub fn edit_position(body: &str, end: usize, text: &str) -> usize {
    let Some(prefix) = body.get(..end) else { return 0 };
    let normalized = editor_text(prefix);
    if text.strip_prefix(normalized.as_ref()).is_some_and(|rest| {
        rest.is_empty() || rest.starts_with('\n') || body[end..].starts_with(|c| c != '\n')
    }) {
        return normalized.encode_utf16().count();
    }
    // A restored draft can differ from the displayed note.
    let line = normalized.bytes().filter(|&b| b == b'\n').count();
    let end = text.match_indices('\n').nth(line).map_or(text.len(), |(i, _)| i);
    text[..end].encode_utf16().count()
}

impl App {
    pub fn index(&mut self) {
        self.picker.recent=self.lib.db.0.prepare("SELECT tag FROM tags JOIN notes ON notes.id=note WHERE trash=0 GROUP BY tag ORDER BY max(created) DESC LIMIT 12").and_then(|mut q|q.query_map([],|r|r.get(0))?.collect()).unwrap_or_default();
        self.heights.clear();
        if let Some(stats) = ok(self.lib.db.stats()) {
            self.count = stats.count as usize;
            self.untagged = stats.untagged;
            self.days = if stats.count == 0 {
                0
            } else {
                Local
                    .timestamp_millis_opt(stats.first)
                    .single()
                    .map_or(0, |d| {
                        (Local::now().date_naive() - d.date_naive()).num_days() + 1
                    })
            };
            self.tags = stats
                .tags
                .into_iter()
                .map(|(s, n)| (s, n as usize))
                .collect();
            self.daycounts = stats
                .days
                .into_iter()
                .map(|(s, n)| (s, n as usize))
                .collect();
        }
        if let Some(tags) = ok(self.lib.db.favorites()) {
            self.pinned = tags.into_iter().collect();
        }
    }
    pub fn current_view(&self) -> View {
        match self.view.as_str() {
            "@all" => View::All,
            "@untagged" => View::Untagged,
            "@rand" => View::Random(self.random.max(1)),
            "@trash" => View::Trash,
            v if v.starts_with('@') => View::Day(v[1..].to_owned()),
            v => View::Tag(v.to_owned()),
        }
    }
    pub unsafe fn query(&self) -> Query {
        let v = self.current_view();
        let today = Local::now().date_naive();
        let days = match self.filter {
            1 => Some(6),
            2 => Some(29),
            4 => Some(0),
            3 => Some(today.weekday().num_days_from_monday() as u64),
            _ => None,
        };
        let since = days
            .and_then(|n| {
                (today - Days::new(n))
                    .and_hms_opt(0, 0, 0)?
                    .and_local_timezone(Local)
                    .earliest()
            })
            .map_or(0, |t| t.timestamp_millis());
        Query {
            view: v,
            search: read(self.search),
            since,
            photos: self.only_img,
            oldest: self.oldest,
        }
    }
    pub unsafe fn load(&mut self, append: bool) {
        let q = self.query();
        if !append {
            self.clear_selection();
            self.searching = !q.search.trim().is_empty();
            self.words = q
                .search
                .split_whitespace()
                .filter(|t| storage::date_range(t).is_none())
                .map(|t| t.to_ascii_lowercase())
                .collect();
            self.total = if self.searching {
                ok(self.lib.db.matches(&q)).unwrap_or(0)
            } else {
                0
            };
        }
        let limit = if !self.searching && matches!(q.view, View::Random(_)) {
            5
        } else {
            20
        };
        let offset = if append { self.notes.len() } else { 0 };
        self.more = false;
        // Fetch at most one extra batch so we can avoid the previous walk without loading the library.
        let avoid =
            limit == 5 && matches!(q.view, View::Random(_)) && !self.previous_batch.is_empty();
        let fetch = if avoid {
            limit + self.previous_batch.len() as i64
        } else {
            limit + 1
        };
        if let Some(mut rows) = ok(self.lib.db.list(&q, fetch, offset as _)) {
            self.more = limit == 20 && rows.len() > 20;
            if avoid {
                if rows
                    .iter()
                    .any(|n| !self.previous_batch.contains(&(n.id as usize)))
                {
                    rows.retain(|n| !self.previous_batch.contains(&(n.id as usize)));
                }
            }
            rows.truncate(limit as usize);
            if !append {
                self.notes.clear();
                self.heights.clear();
            }
            for row in rows {
                let date = Local
                    .timestamp_millis_opt(row.time)
                    .single()
                    .unwrap_or_else(Local::now);
                let mut n = Note {
                    id: row.id as usize,
                    date: date.date_naive(),
                    time: date.format("%H:%M").to_string(),
                    pinned: row.pin,
                    trash: q.view == View::Trash,
                    ..Default::default()
                };
                n.parse(row.body);
                self.notes.push(n)
            }
            self.list = (0..self.notes.len()).collect();
        }
    }
    pub unsafe fn search_now(&mut self) {
        KillTimer(self.win, 85);
        if self.editing > 0 {
            if !self.remember() {
                return;
            }
            self.reset();
        }
        let active = !read(self.search).trim().is_empty();
        if !active {
            self.filter = 0;
            self.only_img = false;
            self.oldest = false;
        }
        if active && !self.searching {
            self.previous_scroll = self.scroll;
        }
        self.scroll = if !active && self.searching {
            self.previous_scroll
        } else {
            0
        };
        self.sel = None;
        self.refresh();
        while !active && self.more && self.notes.len() * 100 < (self.scroll + 900) as usize {
            self.load(true)
        }
        redraw(self.win);
    }
    pub unsafe fn refresh(&mut self) {
        self.load(false)
    }
    pub fn key(&self) -> String {
        if self.editing != 0 {
            format!("edit:{}", self.editing)
        } else {
            format!("new:{}", self.current_view().tag())
        }
    }
    pub unsafe fn remember(&self) -> bool {
        if self.editing == 0 && self.view.starts_with('@') && self.view != "@all" {
            return true;
        }
        let s = read(self.editor);
        let body = if self.editing == 0 && s == self.prefix()
            || self
                .notes
                .iter()
                .any(|n| n.id == self.editing && editor_text(&n.body) == s)
        {
            ""
        } else {
            &s
        };
        ok(self.lib.db.write_draft(&self.key(), body)).is_some()
    }
    pub unsafe fn reset(&mut self) {
        self.editing = 0;
        let draft = if self.view.starts_with('@') && self.view != "@all" {
            String::new()
        } else {
            ok(self.lib.db.draft(&self.key()))
                .flatten()
                .unwrap_or_else(|| self.prefix())
        };
        set(self.editor, &editor_text(&draft));
        self.refresh();
        self.layout_dirty = true;
    }
    pub unsafe fn save(&mut self) {
        let body = read(self.editor);
        let s = body.trim();
        if s.is_empty() || self.editing == 0 && s == self.prefix().trim() {
            self.focus_editor();
            return;
        }
        let key = self.key();
        if ok(self.lib.db.save(self.editing as _, s, &key)).is_none() {
            return;
        }
        KillTimer(self.win, 81);
        if !self.searching {
            self.scroll = 0;
        }
        self.reset();
        self.index();
        self.focus_editor();
    }
    pub unsafe fn toggle(&mut self, id: usize, trash: bool) {
        if self.editing != 0 {
            if !self.remember() {
                return;
            }
            self.reset();
        }
        if ok(self.lib.db.toggle(id as _, trash)).is_some() {
            self.index();
            self.refresh();
        }
    }
    pub unsafe fn delete_selected(&mut self) {
        if self.editing != 0 && !self.remember() {
            return;
        }
        let Some(ids) = &self.sel else { return };
        if ok(self.lib.db.trash_selected(ids)).is_some() {
            self.sel = None;
            self.scroll = 0;
            self.index();
            if self.editing != 0 {
                self.reset();
            } else {
                self.refresh();
            }
        }
    }
    pub unsafe fn selected(&self) -> Result<Vec<notes::Note>> {
        let mut rows = self.lib.db.list(&self.query(), -1, 0)?;
        if let Some(sel) = &self.sel {
            rows.retain(|n| sel.contains(&(n.id as usize)))
        }
        Ok(rows)
    }
    pub unsafe fn export_selected(&self) -> Result<()> {
        let rows = self.selected()?;
        ensure!(!rows.is_empty(), "请先选择笔记");
        if let Some(dir) = rfd::FileDialog::new()
            .set_title("选择导出目录")
            .pick_folder()
        {
            alert(format!(
                "已导出到 {}",
                self.lib.db.export(&dir, &rows)?.display()
            ));
        }
        Ok(())
    }
    pub unsafe fn library_action(&mut self, item: isize) -> Result<()> {
        if item == 0 || !self.remember() {
            return Ok(());
        }
        match item {
            1 => {
                if let Some(dir) = rfd::FileDialog::new()
                    .set_title("选择备份目录")
                    .pick_folder()
                {
                    let path = self.lib.db.backup(&dir)?;
                    alert(format!("备份完成\n{}", path.display()))
                }
            }
            2 => {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("轻笺备份", &["sqlite3"])
                    .pick_file()
                {
                    ensure!(
                        path.canonicalize()? != self.lib.dir.join("slip.sqlite3").canonicalize()?,
                        "请选择备份文件"
                    );
                    let (n, i) = transfer::inspect(&path)?;
                    if rfd::MessageDialog::new().set_title("恢复前确认").set_description(format!("用备份中的 {n} 条笔记、{i} 张图片替换当前笔记库？恢复前会自动备份现有数据。\n{}",path.display())).set_buttons(rfd::MessageButtons::YesNo).show()==rfd::MessageDialogResult::Yes{
 let prev=self.lib.db.restore(&path,&self.lib.dir.join("恢复前备份"))?;
 self.pics.clear();self.sel=None;self.scroll=0;self.side=0;self.view="@all".into();self.filter=0;self.oldest=false;self.only_img=false;self.fold.clear();set(self.search,"");self.index();self.reset();alert(format!("已恢复，原库副本位于\n{}",prev.display()));
 }
                }
            }
            3 => {
                if let Some(dir) = rfd::FileDialog::new()
                    .set_title("导出全部笔记")
                    .pick_folder()
                {
                    let rows = self.lib.db.list(&Query::default(), -1, 0)?;
                    alert(format!(
                        "已导出到 {}",
                        self.lib.db.export(&dir, &rows)?.display()
                    ))
                }
            }
            4 => alert(self.lib.dir.display()),
            _ => {}
        }
        Ok(())
    }
}
