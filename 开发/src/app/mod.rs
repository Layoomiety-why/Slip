use crate::{notes::*, storage::*, transfer, ui::*};
use anyhow::{ensure, Result};
use eframe::egui::*;
use std::{
    collections::{HashMap, HashSet},
    io::Cursor,
    path::PathBuf,
    time::{Duration, Instant},
};
pub struct Slip {
    pub db: Store,
    _lock: std::fs::File,
    pub dir: PathBuf,
    pub q: Query,
    pub rows: Vec<Note>,
    pub stats: Stats,
    pub favorites: Vec<String>,
    pub collapsed: HashSet<String>,
    pub draft: String,
    pub edit: i64,
    pub text: String,
    pub focus: bool,
    pub search_focus: bool,
    pub reset_scroll: bool,
    pub more: bool,
    pub page: usize,
    pub selected: Option<HashSet<i64>>,
    pub images: HashMap<(i64, bool), TextureHandle>,
    pub zoom: Option<i64>,
    pub msg: Option<(String, Instant)>,
    pub start: Instant,
    pub first: bool,
    pub refresh: bool,
    pub stats_dirty: bool,
    pub dirty: Option<Instant>,
}
impl Slip {
    pub fn new(cc: &eframe::CreationContext<'_>, dir: PathBuf, start: Instant) -> Result<Self> {
        setup(&cc.egui_ctx);
        std::fs::create_dir_all(&dir)?;
        let lock = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(dir.join("slip.lock"))?;
        lock.try_lock()
            .map_err(|_| anyhow::anyhow!("此笔记库正在使用，请切回已打开的轻笺窗口。"))?;
        let db = Store::open(&dir)?;
        let q = Query::default();
        let mut rows = db.list(&q, 21, 0)?;
        let more = rows.len() > 20;
        rows.truncate(20);
        let draft = db.draft("new:")?.unwrap_or_default();
        Ok(Self {
            _lock: lock,
            db,
            dir,
            q,
            rows,
            stats: Stats::default(),
            favorites: vec![],
            collapsed: HashSet::new(),
            draft,
            edit: 0,
            text: String::new(),
            focus: true,
            search_focus: false,
            reset_scroll: false,
            more,
            page: 0,
            selected: None,
            images: HashMap::new(),
            zoom: None,
            msg: None,
            start,
            first: true,
            refresh: false,
            stats_dirty: true,
            dirty: None,
        })
    }
    pub fn alert(&mut self, s: impl ToString) {
        self.msg = Some((s.to_string(), Instant::now()))
    }
    pub fn result<T>(&mut self, r: Result<T>) -> Option<T> {
        match r {
            Ok(v) => Some(v),
            Err(e) => {
                self.alert(e);
                None
            }
        }
    }
    pub fn flush(&mut self) -> Result<()> {
        if self.dirty.is_some() {
            self.db.write_draft(
                &format!("new:{}", self.q.view.tag()),
                if self.draft == self.q.view.initial() {
                    ""
                } else {
                    &self.draft
                },
            )?;
            if self.edit != 0 {
                self.db
                    .write_draft(&format!("edit:{}", self.edit), &self.text)?;
            }
            self.dirty = None;
        }
        Ok(())
    }
    pub fn reload(&mut self) -> Result<()> {
        self.flush()?;
        let limit = if matches!(self.q.view, View::Daily | View::Random(_)) {
            5
        } else {
            20
        };
        let mut rows = self.db.list(&self.q, limit + 1, self.page as i64 * limit)?;
        if rows.is_empty() && self.page > 0 {
            self.page -= 1;
            return self.reload();
        }
        self.more = rows.len() > limit as usize && limit == 20;
        rows.truncate(limit as usize);
        self.rows = rows;
        self.refresh = false;
        if self.images.len() > 32 {
            self.images.clear()
        }
        Ok(())
    }
    pub fn nav(&mut self, v: View) -> Result<()> {
        self.flush()?;
        self.edit = 0;
        self.selected = None;
        self.q = Query {
            view: v,
            ..Default::default()
        };
        self.draft = self
            .db
            .draft(&format!("new:{}", self.q.view.tag()))?
            .unwrap_or_else(|| self.q.view.initial());
        self.page = 0;
        self.reset_scroll = true;
        self.refresh = true;
        self.focus = true;
        Ok(())
    }
    pub fn begin(&mut self, n: &Note) -> Result<()> {
        self.flush()?;
        self.text = self
            .db
            .draft(&format!("edit:{}", n.id))?
            .unwrap_or(n.body.clone());
        self.edit = n.id;
        self.focus = true;
        Ok(())
    }
    pub fn save(&mut self, edit: bool) -> Result<()> {
        self.flush()?;
        if edit {
            self.db
                .save(self.edit, &self.text, &format!("edit:{}", self.edit))?;
            self.edit = 0;
        } else {
            ensure!(
                self.draft.trim() != self.q.view.initial().trim(),
                "写点内容再保存"
            );
            self.db
                .save(0, &self.draft, &format!("new:{}", self.q.view.tag()))?;
            self.draft = self.q.view.initial();
            self.page = 0;
            self.reset_scroll = true;
        }
        self.refresh = true;
        self.stats_dirty = true;
        self.focus = true;
        Ok(())
    }
    pub fn paste(&self) -> Result<String> {
        let mut clip = arboard::Clipboard::new()?;
        let img = clip.get_image()?;
        let rgba =
            image::RgbaImage::from_raw(img.width as u32, img.height as u32, img.bytes.into_owned())
                .ok_or_else(|| anyhow::anyhow!("图片格式错误"))?;
        let mut png = Cursor::new(Vec::new());
        rgba.write_to(&mut png, image::ImageFormat::Png)?;
        Ok(format!(
            "\n![图片](slip:{})\n",
            self.db.store_image(png.get_ref())?
        ))
    }
    pub fn texture(&mut self, ctx: &Context, id: i64, big: bool) -> Result<TextureHandle> {
        if let Some(t) = self.images.get(&(id, big)) {
            return Ok(t.clone());
        }
        let img = image::load_from_memory(&self.db.image(id)?)?;
        let max = if big { 2048 } else { 720 };
        let img = if img.width() > max || img.height() > max {
            img.thumbnail(max, max)
        } else {
            img
        }
        .to_rgba8();
        let color =
            ColorImage::from_rgba_unmultiplied([img.width() as _, img.height() as _], img.as_raw());
        let tex = ctx.load_texture(format!("image-{id}"), color, TextureOptions::LINEAR);
        self.images.insert((id, big), tex.clone());
        Ok(tex)
    }
    pub fn backup(&mut self) -> Result<()> {
        self.flush()?;
        if let Some(dir) = rfd::FileDialog::new()
            .set_title("选择备份目录")
            .pick_folder()
        {
            let p = self.db.backup(&dir)?;
            self.alert(format!("备份完成  {}", p.display()))
        }
        Ok(())
    }
    pub fn restore(&mut self) -> Result<()> {
        self.flush()?;
        if let Some(src) = rfd::FileDialog::new()
            .add_filter("轻笺备份", &["sqlite3"])
            .pick_file()
        {
            let (n, i) = transfer::inspect(&src)?;
            let yes = rfd::MessageDialog::new()
                .set_title("恢复轻笺备份")
                .set_description(format!(
                    "将用 {n} 条笔记、{i} 张图片替换当前数据。恢复前将自动备份现有数据。\n{}",
                    src.display()
                ))
                .set_buttons(rfd::MessageButtons::YesNo)
                .show();
            if yes == rfd::MessageDialogResult::Yes {
                let p = self.db.restore(&src, &self.dir.join("恢复前备份"))?;
                self.images.clear();
                self.stats_dirty = true;
                self.nav(View::All)?;
                self.alert(format!("已恢复。旧库保存在 {}", p.display()));
            }
        }
        Ok(())
    }
    pub fn export(&mut self, all: bool) -> Result<()> {
        if let Some(dir) = rfd::FileDialog::new()
            .set_title("选择 Markdown 导出目录")
            .pick_folder()
        {
            let default = Query::default();
            let mut rows = self.db.list(if all { &default } else { &self.q }, -1, 0)?;
            if !all {
                if let Some(s) = &self.selected {
                    rows.retain(|n| s.contains(&n.id))
                }
            }
            let path = self.db.export(&dir, &rows)?;
            self.alert(format!("已导出到 {}", path.display()));
        }
        Ok(())
    }
}
impl eframe::App for Slip {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if self.refresh {
            let r = self.reload();
            if r.is_err() {
                self.refresh = false;
            }
            self.result(r);
        }
        if !self.first && self.stats_dirty {
            self.stats_dirty = false;
            let r = self.db.stats();
            if let Some(stats) = self.result(r) {
                self.stats = stats;
            }
            let r = self.db.favorites();
            if let Some(f) = self.result(r) {
                self.favorites = f;
            }
        }
        if let Some(t) = self.dirty {
            if t.elapsed() > Duration::from_millis(350) {
                let r = self.flush();
                self.result(r);
            } else {
                ctx.request_repaint_after(Duration::from_millis(360));
            }
        }
        if ctx.input(|i| i.viewport().close_requested()) {
            if let Err(e) = self.flush() {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.alert(e)
            }
        }
        self.draw(ctx);
        if self.first {
            self.first = false;

            self.rows.truncate(20);
            if std::env::var_os("SLIP_BENCH").is_some() {
                let _ = std::fs::write(
                    self.dir.join("frame-ms.txt"),
                    self.start.elapsed().as_millis().to_string(),
                );
            }
            ctx.request_repaint();
        }
        if self.stats_dirty
            || self.refresh
            || (self.focus && (self.edit == 0 || self.rows.iter().any(|n| n.id == self.edit)))
        {
            ctx.request_repaint()
        }
    }
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        let _ = self.flush();
    }
}
