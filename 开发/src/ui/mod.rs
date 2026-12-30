use crate::{app::Slip, notes::*, stamp};
use chrono::{Datelike, Local, TimeZone};
use eframe::egui::*;
use pulldown_cmark::{Event as Md, Tag, TagEnd};
use std::time::{Duration, Instant};
const GREEN: Color32 = Color32::from_rgb(44, 204, 126);
const BLUE: Color32 = Color32::from_rgb(90, 133, 243);
const MUTE: Color32 = Color32::from_gray(146);
const BG: Color32 = Color32::from_gray(249);
const INK: Color32 = Color32::from_gray(48);
const WHITE: Color32 = Color32::WHITE;
pub fn setup(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    if let Ok(b) = std::fs::read(r"C:\Windows\Fonts\msyh.ttc") {
        fonts
            .font_data
            .insert("cn".into(), FontData::from_owned(b).into());
        for family in [FontFamily::Proportional, FontFamily::Monospace] {
            fonts.families.get_mut(&family).unwrap().push("cn".into());
        }
    }
    if let Ok(b) = std::fs::read(r"C:\Windows\Fonts\segmdl2.ttf") {
        fonts
            .font_data
            .insert("icons".into(), FontData::from_owned(b).into());
        fonts
            .families
            .get_mut(&FontFamily::Proportional)
            .unwrap()
            .push("icons".into());
    }
    ctx.set_fonts(fonts);
    ctx.set_visuals(Visuals::light());
    ctx.style_mut(|s| {
        s.visuals.panel_fill = BG;
        s.visuals.override_text_color = Some(INK);
        s.visuals.selection.bg_fill = Color32::from_rgb(188, 236, 211);
        s.visuals.hyperlink_color = BLUE;
        s.visuals.window_fill = WHITE;
        s.visuals.widgets.inactive.bg_fill = Color32::from_gray(241);
        s.spacing.item_spacing = vec2(8., 6.);
        s.spacing.button_padding = vec2(9., 5.);
        for style in [TextStyle::Body, TextStyle::Button] {
            s.text_styles.insert(style, FontId::proportional(15.));
        }
    });
}
fn muted(s: impl ToString) -> RichText {
    RichText::new(s.to_string()).color(MUTE).size(13.)
}
fn tile(ui: &mut Ui, s: &str, active: bool, count: Option<i64>) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 29.), Sense::click());
    let color = if active { WHITE } else { INK };
    if active || resp.hovered() {
        ui.painter().rect_filled(
            r,
            8,
            if active {
                GREEN
            } else {
                Color32::from_gray(236)
            },
        );
    }
    let p = ui
        .painter()
        .with_clip_rect(r.shrink2(vec2(if active { 8. } else { 0. }, 0.)));
    p.text(
        r.left_center() + vec2(if active { 10. } else { 1. }, 0.),
        Align2::LEFT_CENTER,
        s,
        FontId::proportional(15.),
        color,
    );
    if let Some(c) = count.filter(|_| active || resp.hovered()) {
        p.text(
            r.right_center() - vec2(12., 0.),
            Align2::RIGHT_CENTER,
            c,
            FontId::proportional(12.),
            color,
        );
    }
    resp
}
fn flat(ui: &mut Ui, s: impl Into<WidgetText>) -> bool {
    ui.add(Button::new(s).frame(false)).clicked()
}
impl Slip {
    fn go(&mut self, v: View) {
        let r = self.nav(v);
        self.result(r);
    }
    fn sidebar(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 2.;
        ui.horizontal(|ui| {
            ui.label(RichText::new("轻笺").strong().size(18.));
            ui.label(
                RichText::new(" Slip ")
                    .color(WHITE)
                    .background_color(MUTE)
                    .size(11.),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.menu_button("···", |ui| {
                    ui.label(muted("本地数据"));
                    ui.label(muted(self.dir.display()));
                    ui.separator();
                    if ui.button("立即备份…").clicked() {
                        ui.close_menu();
                        let r = self.backup();
                        self.result(r);
                    }
                    if ui.button("恢复备份…").clicked() {
                        ui.close_menu();
                        let r = self.restore();
                        self.result(r);
                    }
                    if ui.button("导出全部 Markdown…").clicked() {
                        ui.close_menu();
                        let r = self.export(true);
                        self.result(r);
                    }
                });
            });
        });
        ui.add_space(10.);
        let now = Local::now().date_naive();
        let days = if self.stats.count == 0 {
            0
        } else {
            Local
                .timestamp_millis_opt(self.stats.first)
                .single()
                .map(|t| (now - t.date_naive()).num_days() + 1)
                .unwrap_or(0)
        };
        let w = ui.available_width();
        let (r, _) = ui.allocate_exact_size(vec2(w, 47.), Sense::hover());
        for (i, (n, label)) in [
            (self.stats.count, "笔记"),
            (self.stats.tags.len() as i64, "标签"),
            (days, "天"),
        ]
        .into_iter()
        .enumerate()
        {
            let x = r.left() + (w - 54.) * i as f32 / 2.;
            ui.painter().text(
                pos2(x, r.top()),
                Align2::LEFT_TOP,
                n,
                FontId::proportional(24.),
                MUTE,
            );
            ui.painter().text(
                pos2(x, r.top() + 29.),
                Align2::LEFT_TOP,
                label,
                FontId::proportional(12.),
                MUTE,
            );
        }
        ui.add_space(7.);
        let dx = (w - 8.) / 11.65;
        let dy = dx.min(21.);
        let (r, _) = ui.allocate_exact_size(vec2(w, dy * 7. + 19.), Sense::hover());
        let mut prev = 0;
        for i in 0..84 {
            let d = now - chrono::Duration::days(83 - i);
            let ds = d.to_string();
            let c = *self.stats.days.get(&ds).unwrap_or(&0);
            let pos = r.min + vec2((i / 7) as f32 * dx, (i % 7) as f32 * dy);
            let cell = Rect::from_min_size(pos, Vec2::splat(dy * 0.7));
            let resp = ui
                .interact(cell, ui.id().with(i), Sense::click())
                .on_hover_text(format!("{ds} · {c} 条笔记"));
            let bg = match c {
                0 => Color32::from_gray(237),
                1 => Color32::from_rgb(194, 232, 212),
                2 => Color32::from_rgb(129, 216, 170),
                _ => GREEN,
            };
            ui.painter().rect_filled(cell, 3, bg);
            if resp.hovered() || i == 83 || self.q.view == View::Day(ds.clone()) {
                ui.painter()
                    .rect_stroke(cell, 3, (1., MUTE), StrokeKind::Inside);
            }
            if resp.clicked() {
                self.go(View::Day(ds))
            }
            if i % 7 == 0 && prev != d.month() {
                prev = d.month();
                ui.painter().text(
                    pos2(pos.x, r.bottom() - 18.),
                    Align2::LEFT_TOP,
                    format!("{prev}月"),
                    FontId::proportional(12.),
                    MUTE,
                );
            }
        }
        ui.add_space(12.);
        for (label, v) in [
            ("\u{e80a}   全部笔记", View::All),
            ("\u{e81c}   每日回顾", View::Daily),
            (
                "\u{e8b1}   随机漫步",
                View::Random(Local::now().timestamp_millis() % 100000),
            ),
        ] {
            if tile(
                ui,
                label,
                std::mem::discriminant(&v) == std::mem::discriminant(&self.q.view),
                None,
            )
            .clicked()
            {
                self.go(v)
            }
        }
        ui.add_space(15.);
        ui.label(muted("置顶标签"));
        ui.add_space(4.);
        for t in self.favorites.clone() {
            self.tag_row(ui, &t, true, 0, false)
        }
        ui.add_space(11.);
        ui.label(muted("全部标签"));
        ui.add_space(6.);
        for (t, c) in self.stats.tags.clone() {
            if self
                .collapsed
                .iter()
                .any(|f| t.starts_with(&format!("{f}/")))
            {
                continue;
            }
            let parent = self
                .stats
                .tags
                .iter()
                .any(|(s, _)| s.starts_with(&format!("{t}/")));
            self.tag_row(ui, &t, false, c, parent);
        }
        ui.add_space(15.);
        if tile(ui, "\u{e74d}   回收站", self.q.view == View::Trash, None).clicked() {
            self.go(View::Trash)
        }
    }
    fn tag_row(&mut self, ui: &mut Ui, t: &str, pin: bool, count: i64, parent: bool) {
        ui.push_id((pin, t), |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.;
                let depth = if pin {
                    0
                } else {
                    t.matches('/').count().min(5)
                };
                ui.add_space(depth as f32 * 18.);
                if parent {
                    let closed = self.collapsed.contains(t);
                    if ui
                        .add_sized(
                            [16., 26.],
                            Button::new(if closed { "›" } else { "\u{e70d}" }).frame(false),
                        )
                        .clicked()
                    {
                        if closed {
                            self.collapsed.remove(t);
                        } else {
                            self.collapsed.insert(t.into());
                        }
                    }
                } else {
                    ui.add_space(16.);
                }
                let label = format!(
                    "#   {}",
                    if pin {
                        t
                    } else {
                        t.rsplit('/').next().unwrap()
                    }
                );
                let resp = tile(ui, &label, self.q.view.tag() == t, (!pin).then_some(count));
                if resp.clicked() {
                    self.go(View::Tag(t.to_owned()))
                }
                resp.context_menu(|ui| {
                    if ui
                        .button(if self.favorites.iter().any(|x| x == t) {
                            "取消置顶"
                        } else {
                            "置顶标签"
                        })
                        .clicked()
                    {
                        let r = self.db.favorite(t);
                        self.result(r);
                        self.stats_dirty = true;
                        ui.close_menu();
                    }
                });
            })
        });
    }
    fn header(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            if flat(ui, RichText::new("\u{e80f}").size(20.)) {
                self.go(View::All)
            }
            ui.label(muted("/"));
            ui.label(self.q.view.title());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.menu_button(
                    if self.q.photos || self.q.since > 0 {
                        "筛选 ●"
                    } else {
                        "筛选"
                    },
                    |ui| {
                        let today = Local::now().date_naive();
                        for (name, days) in [
                            ("全部时间", -1),
                            ("本周新增", today.weekday().num_days_from_monday() as i64),
                            ("近 7 天", 6),
                            ("近 30 天", 29),
                        ] {
                            if ui.button(name).clicked() {
                                self.q.since = if days < 0 {
                                    0
                                } else {
                                    (today - chrono::Duration::days(days))
                                        .and_hms_opt(0, 0, 0)
                                        .unwrap()
                                        .and_local_timezone(Local)
                                        .earliest()
                                        .map(|d| d.timestamp_millis())
                                        .unwrap_or(0)
                                };
                                self.filter();
                                ui.close_menu();
                            }
                        }
                        if ui.checkbox(&mut self.q.photos, "只看含图片").changed() {
                            self.filter()
                        }
                    },
                );
                Frame::new()
                    .fill(Color32::from_gray(235))
                    .corner_radius(12)
                    .inner_margin(Margin::symmetric(12, 7))
                    .show(ui, |ui| {
                        ui.allocate_ui_with_layout(
                            vec2(213., 19.),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                if !self.q.search.is_empty() && flat(ui, "×") {
                                    self.q.search.clear();
                                    self.filter()
                                }
                                let r = ui.add(
                                    TextEdit::singleline(&mut self.q.search)
                                        .desired_width(180.)
                                        .frame(false)
                                        .hint_text("搜索     Ctrl+K"),
                                );
                                if self.search_focus {
                                    r.request_focus();
                                    self.search_focus = false;
                                }
                                if r.changed() {
                                    self.filter()
                                }
                            },
                        );
                    });
            });
        });
    }
    fn filter(&mut self) {
        self.page = 0;
        self.selected = None;
        self.reset_scroll = true;
        self.refresh = true;
    }
    fn editor(&mut self, ui: &mut Ui, editing: bool) {
        let id = Id::new((
            "editor",
            if editing { self.edit } else { 0 },
            self.q.view.tag().to_owned(),
        ));
        let mut save = ui.memory(|m| m.has_focus(id))
            && ui.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::Enter));
        let mut cancel = false;
        let mut paste = None;
        let ctx = ui.ctx().clone();
        if ctx.memory(|m| m.has_focus(id))
            && ctx.input(|i| {
                // egui-winit consumes the press event for Ctrl+V.
                i.events.iter().any(|e| {
                    matches!(
                        e,
                        Event::Key {
                            key: Key::V,
                            pressed: false,
                            ..
                        }
                    )
                }) && i.modifiers.ctrl
                    && !i
                        .events
                        .iter()
                        .any(|e| matches!(e,Event::Paste(t) if !t.is_empty()))
            })
        {
            if let Ok(s) = self.paste() {
                paste = Some(s)
            }
        }
        let mut previews = Vec::new();
        for part in (if editing { &self.text } else { &self.draft })
            .clone()
            .split("![图片](slip:")
            .skip(1)
        {
            if let Some(i) = part.split(')').next().and_then(|x| x.parse::<i64>().ok()) {
                if let Ok(tex) = self.texture(&ctx, i, false) {
                    previews.push((i, tex));
                }
            }
        }
        let hint = self.q.view.initial();
        let text = if editing {
            &mut self.text
        } else {
            &mut self.draft
        };
        let mut changed = false;
        Frame::new()
            .fill(WHITE)
            .stroke((1., Color32::from_gray(230)))
            .corner_radius(12)
            .inner_margin(Margin::symmetric(14, 11))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let focus = self.focus && editing == (self.edit != 0);
                let color = if !editing && text == &hint { BLUE } else { INK };
                let mut out = TextEdit::multiline(text)
                    .id(id)
                    .text_color(color)
                    .font(TextStyle::Body)
                    .frame(false)
                    .desired_rows(2)
                    .desired_width(f32::INFINITY)
                    .hint_text("现在的想法是…")
                    .return_key(KeyboardShortcut::new(Modifiers::NONE, Key::Enter))
                    .show(ui);
                changed = out.response.changed();
                if focus {
                    out.response.request_focus();
                    self.focus = false;
                    out.state
                        .cursor
                        .set_char_range(Some(eframe::egui::text::CCursorRange::one(
                            eframe::egui::text::CCursor::new(text.chars().count()),
                        )));
                    out.state.clone().store(&ctx, id);
                }
                let focused = out.response.has_focus();
                let index = out
                    .cursor_range
                    .map(|r| r.primary.ccursor.index)
                    .unwrap_or(text.chars().count());
                let end = text
                    .char_indices()
                    .nth(index)
                    .map(|p| p.0)
                    .unwrap_or(text.len());
                let mut insert = paste.map(|s| (end, s));
                if focused {
                    if let Some(last) = text[..end]
                        .split_whitespace()
                        .last()
                        .filter(|x| x.starts_with('#') && text[..end].ends_with(*x))
                    {
                        let part = &last[1..];
                        if part.chars().all(word) {
                            ui.horizontal_wrapped(|ui| {
                                for (t, _) in self
                                    .stats
                                    .tags
                                    .iter()
                                    .filter(|(t, _)| t.starts_with(part) && t != part)
                                    .take(5)
                                {
                                    if flat(ui, RichText::new(format!("#{t}")).color(BLUE)) {
                                        insert = Some((end - last.len(), format!("#{t} ")))
                                    }
                                }
                            });
                        }
                    }
                }
                if let Some((start, s)) = insert {
                    text.replace_range(start..end, &s);
                    changed = true;
                    out.state
                        .cursor
                        .set_char_range(Some(text::CCursorRange::one(text::CCursor::new(
                            text[..start + s.len()].chars().count(),
                        ))));
                    out.state.store(&ctx, id);
                    out.response.request_focus();
                }
                ui.horizontal(|ui| {
                    for (i, tex) in previews {
                        if ui
                            .add(
                                Image::new(&tex)
                                    .max_size(vec2(62., 48.))
                                    .sense(Sense::click()),
                            )
                            .clicked()
                        {
                            self.zoom = Some(i);
                        }
                        if flat(ui, "×") {
                            *text = text.replacen(&format!("![图片](slip:{i})"), "", 1);
                            changed = true;
                        }
                    }
                    if editing && flat(ui, muted("取消")) {
                        cancel = true
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let (r, resp) = ui.allocate_exact_size(vec2(44., 27.), Sense::click());
                        ui.painter().rect_filled(r, 6, GREEN);
                        let c = r.center();
                        for sign in [-1., 1.] {
                            ui.painter().add(Shape::convex_polygon(
                                vec![
                                    c + vec2(-7., sign * 7.),
                                    c + vec2(8., 0.),
                                    c + vec2(-7., sign * 1.),
                                ],
                                WHITE,
                                Stroke::NONE,
                            ));
                        }
                        save |= resp.on_hover_text("保存  Ctrl + Enter").clicked();
                    });
                });
                if editing && ctx.input(|i| i.key_pressed(Key::Escape)) {
                    cancel = true
                }
            });
        if changed {
            self.dirty = Some(Instant::now());
            ctx.request_repaint();
        }
        if save {
            let r = self.save(editing);
            self.result(r);
        }
        if cancel {
            if self
                .rows
                .iter()
                .any(|n| n.id == self.edit && n.body != self.text)
                && rfd::MessageDialog::new()
                    .set_title("轻笺")
                    .set_description("放弃本次修改？")
                    .set_buttons(rfd::MessageButtons::YesNo)
                    .show()
                    != rfd::MessageDialogResult::Yes
            {
                return;
            }
            let r = self.db.write_draft(&format!("edit:{}", self.edit), "");
            if self.result(r).is_some() {
                self.edit = 0;
            }
        }
    }
    fn body(&mut self, ui: &mut Ui, n: &Note) -> bool {
        let mut dbl = false;
        let (mut bold, mut italic, mut strike, mut code, mut header, mut skip) =
            (false, false, false, false, false, false);
        let mut link = None;
        let mut numbers: Vec<Option<u64>> = vec![];
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = vec2(0., 10.);
            ui.horizontal_wrapped(|ui| {
                ui.set_min_height(18.);
                for event in markdown(&n.body) {
                    match event {
                        Md::Start(Tag::Image { dest_url, .. }) => {
                            skip = true;
                            if let Some(id) = dest_url
                                .strip_prefix("slip:")
                                .and_then(|x| x.parse::<i64>().ok())
                            {
                                match self.texture(ui.ctx(), id, false) {
                                    Ok(tex) => {
                                        if ui
                                            .add(
                                                Image::new(&tex)
                                                    .max_width(ui.available_width().max(100.))
                                                    .max_height(200.)
                                                    .sense(Sense::click()),
                                            )
                                            .clicked()
                                        {
                                            self.zoom = Some(id)
                                        }
                                    }
                                    Err(_) => {
                                        ui.label(muted("[图片不可用]"));
                                    }
                                }
                            } else {
                                ui.label(muted("[外部图片]"));
                            }
                        }
                        Md::End(TagEnd::Image) => skip = false,
                        _ if skip => {}
                        Md::Start(Tag::Strong) => bold = true,
                        Md::End(TagEnd::Strong) => bold = false,
                        Md::Start(Tag::Emphasis) => italic = true,
                        Md::End(TagEnd::Emphasis) => italic = false,
                        Md::Start(Tag::Strikethrough) => strike = true,
                        Md::End(TagEnd::Strikethrough) => strike = false,
                        Md::Start(Tag::CodeBlock(_)) => code = true,
                        Md::End(TagEnd::CodeBlock) => {
                            code = false;
                            ui.end_row();
                        }
                        Md::Start(Tag::Heading { .. }) => header = true,
                        Md::End(TagEnd::Heading(_)) => {
                            header = false;
                            ui.end_row();
                        }
                        Md::Start(Tag::Link { dest_url, .. }) => link = Some(dest_url.to_string()),
                        Md::End(TagEnd::Link) => link = None,
                        Md::Start(Tag::List(v)) => numbers.push(v),
                        Md::End(TagEnd::List(_)) => {
                            numbers.pop();
                        }
                        Md::Start(Tag::Item) => {
                            if let Some(Some(i)) = numbers.last_mut() {
                                ui.label(format!(" {i}.  "));
                                *i += 1;
                            } else {
                                ui.label(" •  ");
                            }
                        }
                        Md::End(TagEnd::Item)
                        | Md::End(TagEnd::Paragraph)
                        | Md::SoftBreak
                        | Md::HardBreak => ui.end_row(),
                        Md::TaskListMarker(t) => {
                            ui.label(if t { "[x] " } else { "[ ] " });
                        }
                        Md::Code(s) => {
                            ui.code(s.to_string());
                        }
                        Md::Text(t) => {
                            if let Some(url) = &link {
                                if url.starts_with("https://") || url.starts_with("http://") {
                                    ui.hyperlink_to(t.to_string(), url);
                                    continue;
                                }
                            }
                            if code {
                                ui.code(t.to_string());
                                continue;
                            }
                            for (piece, tag) in chunks(&t) {
                                if tag {
                                    let b = Button::new(
                                        RichText::new(format!(" {piece} ")).size(13.).color(BLUE),
                                    )
                                    .fill(Color32::from_rgb(237, 242, 255))
                                    .stroke(Stroke::NONE)
                                    .corner_radius(8);
                                    if ui.add(b).clicked() {
                                        self.go(View::Tag(piece[1..].into()))
                                    }
                                } else {
                                    let mut text =
                                        RichText::new(piece).size(if header { 18. } else { 15. });
                                    if bold || header {
                                        text = text.strong()
                                    }
                                    if italic {
                                        text = text.italics()
                                    }
                                    if strike {
                                        text = text.strikethrough()
                                    }
                                    dbl |= ui
                                        .add(Label::new(text).sense(Sense::click()).wrap())
                                        .double_clicked();
                                }
                            }
                        }
                        _ => {}
                    }
                }
            });
        });
        dbl
    }
    fn card(&mut self, ui: &mut Ui, n: &Note) {
        if n.id == self.edit {
            self.editor(ui, true);
            return;
        }
        let trash = self.q.view == View::Trash;
        let frame = Frame::new().fill(WHITE).corner_radius(12).inner_margin(16);
        let mut edit = false;
        let card = frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                if let Some(s) = &mut self.selected {
                    let mut checked = s.contains(&n.id);
                    if ui.checkbox(&mut checked, "").changed() {
                        if checked {
                            s.insert(n.id);
                        } else {
                            s.remove(&n.id);
                        }
                    }
                }
                ui.label(muted(stamp(n.time)));
                if n.pin {
                    ui.label(muted("置顶"));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if trash {
                        if flat(ui, "恢复") {
                            let r = self.db.toggle(n.id, true);
                            self.result(r);
                            self.refresh = true;
                            self.stats_dirty = true;
                        }
                    } else {
                        ui.menu_button("···", |ui| {
                            if ui.button("编辑").clicked() {
                                edit = true;
                                ui.close_menu();
                            }
                            if ui.button("复制 Markdown").clicked() {
                                ui.ctx().copy_text(n.body.clone());
                                ui.close_menu();
                            }
                            if ui.button("复制纯文本").clicked() {
                                let mut s = String::new();
                                for ev in markdown(&n.body) {
                                    match ev {
                                        Md::Text(t) | Md::Code(t) => s.push_str(&t),
                                        Md::End(TagEnd::Paragraph)
                                        | Md::SoftBreak
                                        | Md::HardBreak => s.push('\n'),
                                        _ => {}
                                    }
                                }
                                ui.ctx().copy_text(s);
                                ui.close_menu();
                            }
                            if ui.button(if n.pin { "取消置顶" } else { "置顶" }).clicked() {
                                let r = self.db.toggle(n.id, false);
                                self.result(r);
                                self.refresh = true;
                                ui.close_menu();
                            }
                            if ui.button("多选").clicked() {
                                self.selected = Some([n.id].into_iter().collect());
                                ui.close_menu();
                            }
                            if ui
                                .button(
                                    RichText::new("移到回收站")
                                        .color(Color32::from_rgb(210, 78, 78)),
                                )
                                .clicked()
                            {
                                let r = self.db.toggle(n.id, true);
                                self.result(r);
                                self.selected = None;
                                self.stats_dirty = true;
                                self.refresh = true;
                                ui.close_menu();
                            }
                        });
                    }
                });
            });
            ui.add_space(9.);
            edit |= self.body(ui, n);
        });
        // The card body includes selectable labels and the space between paragraphs.
        if card.response.contains_pointer()
            && self.zoom.is_none()
            && ui.input(|i| i.pointer.button_double_clicked(PointerButton::Primary))
        {
            edit = true;
        }
        if !trash && edit {
            let r = self.begin(n);
            self.result(r);
        }
    }
    pub fn draw(&mut self, ctx: &Context) {
        if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::K)) {
            self.search_focus = true;
            self.focus = false;
        }
        let w = (ctx.screen_rect().width() * 0.24).clamp(225., 360.);
        SidePanel::left("sidebar")
            .exact_width(w)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::new().fill(BG).inner_margin(Margin {
                left: 23,
                right: 15,
                top: 18,
                bottom: 15,
            }))
            .show(ctx, |ui| {
                ScrollArea::vertical().id_salt("side").show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    self.sidebar(ui)
                });
            });
        CentralPanel::default()
            .frame(Frame::new().fill(BG).inner_margin(Margin {
                left: 3,
                right: 19,
                top: 12,
                bottom: 8,
            }))
            .show(ctx, |ui| {
                self.header(ui);
                ui.add_space(7.);
                if let Some(sel) = self.selected.clone() {
                    ui.horizontal(|ui| {
                        ui.label(format!("已选 {} 条", sel.len()));
                        if ui.button("合并复制").clicked() {
                            let r = self.db.list(&self.q, -1, 0);
                            if let Some(rows) = self.result(r) {
                                ctx.copy_text(
                                    rows.iter()
                                        .filter(|n| sel.contains(&n.id))
                                        .map(|n| n.body.clone())
                                        .collect::<Vec<_>>()
                                        .join("\n\n---\n\n"),
                                );
                            }
                        }
                        if ui.button("导出 Markdown").clicked() {
                            let r = self.export(false);
                            self.result(r);
                        }
                        if flat(ui, "完成") {
                            self.selected = None;
                        }
                    });
                }
                let mut scroll = ScrollArea::vertical()
                    .id_salt("notes")
                    .auto_shrink([false, false]);
                if self.reset_scroll {
                    scroll = scroll.vertical_scroll_offset(0.);
                    self.reset_scroll = false;
                }
                scroll.show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 10.;
                    if matches!(self.q.view, View::All | View::Tag(_)) {
                        self.editor(ui, false);
                    }
                    if self.rows.is_empty() {
                        ui.add_space(45.);
                        ui.vertical_centered(|ui| {
                            ui.label(muted(
                                if self.stats.count == 0 && self.q.view == View::All {
                                    "在上方写下第一条笔记，按 Ctrl + Enter 保存"
                                } else {
                                    "这里还没有符合条件的笔记"
                                },
                            ));
                        });
                    }
                    for n in self.rows.clone() {
                        ui.push_id(n.id, |ui| self.card(ui, &n));
                    }
                    ui.horizontal(|ui| {
                        if self.page > 0 && ui.button("上一页").clicked() {
                            self.page -= 1;
                            self.refresh = true;
                            self.reset_scroll = true;
                        }
                        if self.more && ui.button("下一页").clicked() {
                            self.page += 1;
                            self.refresh = true;
                            self.reset_scroll = true;
                        }
                    });
                });
            });
        if self.focus && !matches!(self.q.view, View::All | View::Tag(_)) && self.edit == 0 {
            self.focus = false;
        }
        if let Some(id) = self.zoom {
            let mut open = true;
            Window::new("图片")
                .collapsible(false)
                .open(&mut open)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    if let Ok(tex) = self.texture(ctx, id, true) {
                        if ui
                            .add(
                                Image::new(&tex)
                                    .max_size(ctx.screen_rect().size() * 0.8)
                                    .sense(Sense::click()),
                            )
                            .clicked()
                        {
                            self.zoom = None
                        }
                    }
                });
            if !open || ctx.input(|i| i.key_pressed(Key::Escape)) {
                self.zoom = None;
            }
        }
        if let Some((msg, t)) = &self.msg {
            if t.elapsed() < Duration::from_secs(5) {
                Area::new("notice".into())
                    .anchor(Align2::CENTER_BOTTOM, vec2(0., -28.))
                    .order(Order::Foreground)
                    .show(ctx, |ui| {
                        Frame::new()
                            .fill(INK)
                            .inner_margin(12)
                            .corner_radius(9)
                            .show(ui, |ui| ui.label(RichText::new(msg).color(WHITE)));
                    });
                ctx.request_repaint_after(Duration::from_secs(1));
            } else {
                self.msg = None
            }
        }
    }
}
