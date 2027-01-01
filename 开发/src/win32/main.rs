#![windows_subsystem = "windows"]
mod backend;
mod batch;
mod card_menu;
mod input;
mod instance;
#[path = "../notes/mod.rs"]
mod notes;
mod picker;
mod probe;
mod rich;
mod selection;
mod settings;
#[path = "../storage/mod.rs"]
mod storage;
#[path = "../transfer/mod.rs"]
mod transfer;
mod update;
use backend::{alert, ok, stamp, Library};
use probe::{probe, run_config};
mod layout;
mod model;
mod paint;
#[cfg(test)]
mod tests;
use chrono::{Datelike, Days, Local};
use model::*;
use paint::*;
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet, HashMap},
    ptr::{null, null_mut},
    time::Instant,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{
        DataExchange::*,
        LibraryLoader::GetModuleHandleW,
        Memory::*,
        Ole::{CF_BITMAP, CF_UNICODETEXT},
    },
    UI::{
        Controls::{EM_GETLINECOUNT, EM_REPLACESEL, EM_SETLIMITTEXT, EM_SETMARGINS, EM_SETSEL},
        HiDpi::*,
        Input::KeyboardAndMouse::*,
        Shell::SetCurrentProcessExplicitAppUserModelID,
        WindowsAndMessaging::*,
    },
};
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
unsafe fn read(e: HWND) -> String {
    let mut v = vec![0; GetWindowTextLengthW(e) as usize + 1];
    let len = GetWindowTextW(e, v.as_mut_ptr(), v.len() as _);
    String::from_utf16_lossy(&v[..len as usize])
        .replace("\r\n", "\n")
        .replace(['\r', '\u{b}'], "\n")
}
unsafe fn set(e: HWND, s: &str) {
    SetWindowTextW(e, wide(&s.replace('\n', "\r\n")).as_ptr());
    let end = s.encode_utf16().count();
    SendMessageW(e, EM_SETSEL, end, end as _);
    if GetWindowLongW(e, GWL_STYLE) & ES_MULTILINE != 0 {
        if s.is_empty() {
            rich::defaults(e);
        }
        rich::style(e);
    }
}
#[derive(Clone, Debug, PartialEq)]
enum Act {
    Settings,
    Update,
    Website(bool),
    Go(String),
    Theme(bool),
    Sidebar,
    Shuffle,
    Fold(String),
    PinTag(String),
    TagRow(String, bool),
    TagMenu(String, bool),
    Save,
    Cancel,
    Edit(usize),
    Menu(usize),
    Choose(usize, isize),
    Filter,
    Clear,
    Zoom(String),

    Remove(String),
    Library,
    Export,
    Batch,
    Heat,
    AddTags,
    PickTag(String),
    ApplyTags,
    CancelTags,
    DeleteSelected,
    Done,
    Select(usize),
    Restore(usize),
}
struct Hit(i32, i32, i32, i32, Act);
thread_local! {static UI:RefCell<Option<App>>=const{RefCell::new(None)};}
struct App {
    win: HWND,
    editor: HWND,
    search: HWND,
    fonts: Fonts,
    notes: Vec<Note>,
    pics: HashMap<String, Photo>,
    view: String,
    editing: usize,
    lib: Library,
    more: bool,
    fold: BTreeSet<String>,
    pinned: BTreeSet<String>,
    cards: HashMap<usize, selection::CardText>,
    selection: Option<selection::Selection>,
    hits: Vec<Hit>,
    scroll: i32,
    side: i32,
    max: i32,
    max_side: i32,
    collapsed: bool,
    left: i32,
    filter: i32,
    only_img: bool,
    oldest: bool,
    words: Vec<String>,
    total: usize,
    searching: bool,
    previous_scroll: i32,
    random: i64,
    zoom: Option<String>,
    theme_slide: Option<Instant>,
    editor_photo: bool,
    hover: Option<Act>,
    sel: Option<BTreeSet<usize>>,
    list: Vec<usize>,
    tags: BTreeMap<String, usize>,
    daycounts: BTreeMap<String, usize>,
    count: usize,
    untagged: i64,
    menu_tag: (String, bool),
    heat_hidden: bool,
    tagging: bool,
    rename: HWND,
    renaming: Option<(String, bool)>,
    rename_error: &'static str,
    days: i64,
    wheel_delta: i32,
    layout_dirty: bool,
    heights: HashMap<usize, i32>,
    layout_width: i32,
    exercise: i32,
    benchmark: bool,
    picker: picker::Picker,
    previous_batch: Vec<usize>,
    settings: update::Settings,
    skip_release: bool,
}
impl App {
    unsafe fn init(win: HWND, lib: Library) -> Self {
        let fonts = Fonts::new(GetDpiForWindow(win) as _);
        let night = std::fs::read(lib.dir.join("theme.txt")).is_ok_and(|t| t == b"dark");
        let heat_hidden = lib.dir.join("heat-hidden").exists();
        apply_theme(win, night);
        rich::load();
        let make = |style| {
            let e = CreateWindowExW(
                0,
                wide(if style == ES_AUTOHSCROLL as u32 {
                    "EDIT"
                } else {
                    "RICHEDIT50W"
                })
                .as_ptr(),
                null(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | style,
                0,
                0,
                0,
                0,
                win,
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            assert!(!e.is_null());
            SendMessageW(e, WM_SETFONT, fonts.handles[0] as _, 0);
            SendMessageW(e, EM_SETMARGINS, 3, 0);
            SendMessageW(
                e,
                EM_SETLIMITTEXT,
                if style == ES_AUTOHSCROLL as u32 {
                    512
                } else {
                    200000
                },
                0,
            );
            e
        };
        let editor = make((ES_MULTILINE | ES_WANTRETURN | ES_AUTOVSCROLL) as u32);
        rich::init(editor);
        let search = make(ES_AUTOHSCROLL as u32);
        let rename = make(ES_AUTOHSCROLL as u32);
        ShowWindow(rename, SW_HIDE);
        windows_sys::Win32::UI::Shell::SetWindowSubclass(search, Some(hint_proc), 1, 0);
        let mut app = Self {
            win,
            fonts,
            editor,
            search,
            cards: HashMap::new(),
            selection: None,
            notes: Vec::new(),
            pics: HashMap::new(),
            view: "@all".into(),
            editing: 0,
            lib,
            more: false,
            fold: BTreeSet::new(),
            pinned: BTreeSet::new(),
            hits: vec![],
            scroll: 0,
            side: 0,
            max: 0,
            max_side: 0,
            collapsed: false,
            left: 0,
            filter: 0,
            only_img: false,
            oldest: false,
            words: vec![],
            total: 0,
            searching: false,
            previous_scroll: 0,
            random: 0,
            zoom: None,
            theme_slide: None,
            editor_photo: false,
            hover: None,
            sel: None,
            list: vec![],
            tags: BTreeMap::new(),
            daycounts: BTreeMap::new(),
            count: 0,
            untagged: 0,
            menu_tag: Default::default(),
            tagging: false,
            heat_hidden,
            rename,
            renaming: None,
            rename_error: "",
            days: 0,
            wheel_delta: 0,
            layout_dirty: true,
            heights: HashMap::new(),
            layout_width: 0,
            exercise: 0,
            benchmark: false,
            picker: Default::default(),
            previous_batch: vec![],
            settings: Default::default(),
            skip_release: false,
        };
        app.reset();
        app
    }
    fn prefix(&self) -> String {
        self.current_view().initial()
    }
    unsafe fn focus_editor(&self) {
        if IsWindowVisible(self.editor) != 0 {
            SetFocus(self.editor);
        } else {
            PostMessageW(self.win, WM_APP + 1, 0, 0);
        }
    }
    unsafe fn menu(&self, labels: &[&str]) -> u32 {
        let m = CreatePopupMenu();
        for (i, label) in labels.iter().enumerate() {
            AppendMenuW(m, MF_STRING, i + 1, wide(label).as_ptr());
        }
        let mut p = POINT { x: 0, y: 0 };
        GetCursorPos(&mut p);
        let id = TrackPopupMenu(
            m,
            TPM_RETURNCMD | TPM_RIGHTALIGN,
            p.x,
            p.y,
            0,
            self.win,
            null(),
        ) as u32;
        DestroyMenu(m);
        id
    }
    unsafe fn edit_note(&mut self, id: usize, click_y: Option<i32>) {
        if !self.remember() {
            return;
        }
        let Some(n) = self.notes.iter().find(|n| n.id == id) else {
            return;
        };
        self.editing = id;
        let draft = ok(self.lib.db.draft(&self.key())).flatten();
        let text = backend::editor_text(draft.as_deref().unwrap_or(&n.body));
        let pos = click_y
            .and_then(|y| self.cards.get(&id)?.edit_end(&n.body, y))
            .map_or(0, |end| backend::edit_position(&n.body, end, &text));
        set(self.editor, &text);
        SendMessageW(self.editor, EM_SETSEL, pos, pos as _);
        SendMessageW(self.editor, windows_sys::Win32::UI::Controls::EM_SCROLLCARET, 0, 0);
        self.layout_dirty = true;
        self.focus_editor();
    }

    unsafe fn act(&mut self, a: Act, right: bool, dbl: bool) {
        if self.zoom.take().is_some() {
            self.layout_dirty = true;
            return;
        }
        if right {
            if let Act::TagMenu(t, pin) | Act::TagRow(t, pin) = &a {
                self.tag_menu(t, *pin);
                return;
            }
            if let Act::Go(t) = a {
                if !t.starts_with('@')
                    && self.menu(&[if self.pinned.contains(&t) {
                        "取消置顶"
                    } else {
                        "置顶标签"
                    }]) == 1
                {
                    self.act(Act::PinTag(t), false, false)
                }
            }
            return;
        }
        let shuffle = a == Act::Shuffle;
        match a {
            Act::TagMenu(t, pin) => self.tag_menu(&t, pin),
            Act::TagRow(..) | Act::Go(_) | Act::Shuffle => {
                let v = if let Act::Go(v) | Act::TagRow(v, _) = a {
                    v
                } else {
                    "@rand".into()
                };
                if !self.remember() {
                    return;
                }
                KillTimer(self.win, 85);
                self.oldest = false;
                self.previous_batch.clear();
                if shuffle && self.view == "@rand" && !self.searching {
                    self.previous_batch = self.notes.iter().map(|n| n.id).collect();
                }
                self.view = v;
                self.scroll = 0;
                self.filter = 0;
                self.only_img = false;
                self.random = Local::now().timestamp_micros();
                self.sel = None;
                set(self.search, "");
                self.reset();
                self.focus_editor();
            }
            Act::Theme(night) => {
                if dark() != night {
                    if ok(std::fs::write(
                        self.lib.dir.join("theme.txt"),
                        if night { "dark" } else { "light" },
                    )
                    .map_err(Into::into))
                    .is_none()
                    {
                        return;
                    }
                    self.picker.hide();
                    apply_theme(self.win, night);
                    self.theme_slide = (SetTimer(self.win, 86, 16, None) != 0).then(Instant::now);
                    rich::background(self.editor);
                    rich::style(self.editor);
                    InvalidateRect(self.search, null(), 1);
                    InvalidateRect(self.editor, null(), 1);
                    redraw(self.win);
                }
            }
            Act::Sidebar => {
                self.collapsed = !self.collapsed;
                self.hover = None;
                self.picker.hide();
                self.layout_dirty = true;
                redraw(self.win);
            }
            Act::Fold(t) => {
                if !self.fold.remove(&t) {
                    self.fold.insert(t);
                }
            }
            Act::PinTag(t) => {
                if ok(self.lib.db.favorite(&t)).is_none() {
                    return;
                }
                if !self.pinned.remove(&t) {
                    self.pinned.insert(t);
                }
            }
            Act::Save => self.save(),
            Act::Cancel => {
                if ok(self.lib.db.write_draft(&self.key(), "")).is_none() {
                    return;
                }
                self.reset();
            }
            Act::Edit(i) => {
                if self.sel.is_some() {
                    self.act(Act::Select(i), false, false)
                } else if dbl && self.view != "@trash" {
                    self.edit_note(i, None);
                }
            }
            Act::Menu(i) => {
                let Some(n) = self.notes.iter().position(|n| n.id == i) else {
                    return;
                };
                self.card_menu(
                    i,
                    [
                        "编辑",
                        "复制纯文本",
                        "复制 Markdown",
                        if self.notes[n].pinned {
                            "取消置顶"
                        } else {
                            "置顶"
                        },
                        "多选",
                        "删除",
                    ],
                );
            }
            Act::Choose(i, item) => {
                let Some(n) = self.notes.iter().position(|n| n.id == i) else {
                    return;
                };
                match item {
                    1 => self.act(Act::Edit(i), false, true),
                    2 => {
                        let mut plain = String::new();
                        for p in &self.notes[n].parts {
                            match p {
                                Piece::Text(s, _) => plain.push_str(s),
                                Piece::Tag(s) => plain.push_str(&format!("#{s}")),
                                Piece::Break => plain.push_str("\r\n"),
                                _ => {}
                            }
                        }
                        copy_text(self.win, &plain)
                    }
                    3 => copy_text(self.win, &self.notes[n].body),
                    4 => {
                        self.scroll = 0;
                        self.toggle(i, false);
                    }
                    5 => self.sel = Some([i].into_iter().collect()),
                    6 => self.toggle(i, true),
                    _ => {}
                }
            }
            Act::Clear => {
                set(self.search, "");
                self.search_now();
                self.focus_editor();
            }
            Act::Filter => {
                if self.editing != 0 {
                    if !self.remember() {
                        return;
                    }
                    self.reset();
                }
                let choice = self.menu(&[
                    "全部时间",
                    "近 7 天",
                    "近 30 天",
                    "本周新增",
                    if self.only_img {
                        "取消仅含图片"
                    } else {
                        "只看含图片"
                    },
                    "重置筛选",
                    "今天",
                    "自定义日期范围…",
                    if self.oldest {
                        "最新优先"
                    } else {
                        "最早优先"
                    },
                ]);
                if choice != 0 {
                    self.sel = None;
                }
                match choice {
                    1..=4 => self.filter = choice as i32 - 1,
                    5 => self.only_img ^= true,
                    7 => self.filter = 4,
                    8 => {
                        let today = Local::now().date_naive();
                        let prefix = read(self.search)
                            .split_whitespace()
                            .filter(|t| storage::date_range(t).is_none())
                            .collect::<Vec<_>>()
                            .join(" ");
                        let value = format!("{}..{}", today - Days::new(30), today);
                        set(self.search, &format!("{value} {prefix}"));
                        self.filter = 0;
                        self.search_now();
                        SetFocus(self.search);
                        SendMessageW(self.search, EM_SETSEL, 0, 22);
                        return;
                    }
                    9 => self.oldest = !self.oldest,
                    6 => {
                        self.oldest = false;
                        let old = read(self.search);
                        if old
                            .split_whitespace()
                            .any(|t| storage::date_range(t).is_some())
                        {
                            set(
                                self.search,
                                &old.split_whitespace()
                                    .filter(|t| storage::date_range(t).is_none())
                                    .collect::<Vec<_>>()
                                    .join(" "),
                            );
                        }
                        self.filter = 0;
                        self.only_img = false
                    }
                    _ => {}
                }
                self.scroll = 0;
                self.refresh();
            }
            Act::Zoom(t) => {
                self.pics.remove(&t);
                self.zoom = Some(t);
                self.layout_dirty = true;
            }
            Act::Remove(t) => {
                let s = read(self.editor);
                let mut src = s.clone();
                if let Some((start, _)) = s.split_once(&format!("](slip:{t})")) {
                    if let Some(idx) = start.rfind("![") {
                        src.replace_range(idx..start.len() + 8 + t.len(), "")
                    }
                }
                set(self.editor, &src);
            }

            Act::Settings => {
                if self.settings.open {
                    self.settings.close(self.win);
                    self.focus_editor();
                } else {
                    self.picker.hide();
                    SetFocus(self.win);
                    self.settings.open = true;
                }
                self.hits.clear();
                redraw(self.win);
            }
            Act::Website(log) => {
                let url = format!("{}{}", update::REPO, if log { "/releases" } else { "" });
                windows_sys::Win32::UI::Shell::ShellExecuteW(
                    self.win,
                    wide("open").as_ptr(),
                    wide(&url).as_ptr(),
                    null(),
                    null(),
                    SW_SHOWNORMAL,
                );
            }
            Act::Update => self.settings.start(self.win),
            Act::Library => {
                self.library_menu();
            }
            Act::Export => {
                ok(self.export_selected());
            }
            Act::Heat => {
                let path = self.lib.dir.join("heat-hidden");
                let result = if self.heat_hidden {
                    std::fs::remove_file(path)
                } else {
                    std::fs::write(path, [])
                };
                if ok(result.map_err(Into::into)).is_some() {
                    self.heat_hidden = !self.heat_hidden;
                    self.side = 0;
                }
            }
            Act::AddTags | Act::PickTag(_) | Act::ApplyTags | Act::CancelTags => self.tag_action(a),
            Act::Batch => {
                if self.view == "@rand" && !self.searching {
                    self.sel = Some(self.notes.iter().map(|n| n.id).collect());
                } else if let Some(ids) = ok(self.lib.db.matching_ids(&self.query())) {
                    self.sel = Some(ids);
                }
            }
            Act::DeleteSelected => {
                let Some(ids) = self.sel.as_ref().filter(|s| !s.is_empty()) else {
                    return;
                };
                if self.view == "@trash" {
                    return;
                }
                let message = format!(
                    "将选中的 {} 条笔记移到回收站？\n可在回收站恢复。",
                    ids.len()
                );
                if MessageBoxW(
                    self.win,
                    wide(&message).as_ptr(),
                    wide("删除笔记").as_ptr(),
                    MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2,
                ) == IDYES
                {
                    self.delete_selected();
                }
            }
            Act::Done => self.sel = None,
            Act::Select(i) => {
                if let Some(ids) = &mut self.sel {
                    if !ids.remove(&i) {
                        ids.insert(i);
                    }
                }
            }
            Act::Restore(i) => self.toggle(i, true),
        }
    }
    unsafe fn invalidate_hover(&self, action: Option<&Act>) {
        let Some(action) = action else { return };
        let d = self.fonts.dpi;
        for Hit(x, y, w, h, a) in &self.hits {
            if a != action || *h <= 0 {
                continue;
            }
            let (l, t, r, b) = match a {
                Act::Go(t) if t.starts_with('@') && t.len() == 11 => (0, 0, self.left, 10000),
                Act::TagRow(..) | Act::TagMenu(..) | Act::Go(_) | Act::Fold(_)
                    if *x < self.left =>
                {
                    (0, *y - 2, self.left, *y + h + 2)
                }
                Act::PickTag(_) | Act::Heat => (*x, *y, *x + w, *y + h),
                Act::Sidebar => (*x - 72, *y - 2, *x + 142, 78),
                Act::Select(_) => (*x, *y, *x + 40, *y + h),
                Act::Settings
                | Act::Update
                | Act::Website(_)
                | Act::Save
                | Act::Shuffle
                | Act::Theme(_) => (*x - 2, *y - 2, *x + w + 2, *y + h + 2),
                _ => continue,
            };
            let rect = RECT {
                left: px(l, d),
                top: px(t, d),
                right: px(r, d),
                bottom: px(b, d),
            };
            InvalidateRect(self.win, &rect, 0);
        }
    }
    unsafe fn hover_at(&mut self, next: Option<Act>) {
        if self.hover == next {
            return;
        }
        self.invalidate_hover(self.hover.as_ref());
        self.invalidate_hover(next.as_ref());
        self.hover = next;
    }
    fn hit(&self, x: i32, y: i32) -> Option<Act> {
        self.hits
            .iter()
            .rev()
            .find(|Hit(l, t, w, h, _)| x >= *l && y >= *t && x < l + w && y < t + h)
            .map(|h| h.4.clone())
    }
}
const COMPOSE_HINT: &str = "现在的想法是...";
unsafe extern "system" fn hint_proc(
    w: HWND,
    msg: u32,
    a: usize,
    b: isize,
    id: usize,
    font: usize,
) -> isize {
    if id == 2 && msg == WM_PAINT && rich::paint_selection(w) {
        return 0;
    }
    let result = windows_sys::Win32::UI::Shell::DefSubclassProc(w, msg, a, b);
    if id == 2 && font == 0 {
        return result;
    }
    let editor = font != 0;
    if msg == WM_PAINT
        && GetWindowTextLengthW(w) == 0
        && (if editor {
            !input::composing(w)
        } else {
            GetFocus() != w
        })
    {
        let dc = GetDC(w);
        let old = SaveDC(dc);
        let mut r = std::mem::zeroed();
        GetClientRect(w, &mut r);
        SelectObject(
            dc,
            if editor {
                font as _
            } else {
                SendMessageW(w, WM_GETFONT, 0, 0) as _
            },
        );
        SetBkMode(dc, TRANSPARENT as _);
        SetTextColor(dc, rgb(if editor { GRAY } else { 0xaaaaaa }));
        if editor {
            r.left += px(2, GetDpiForWindow(w) as _);
            r.bottom = 2 * rich::first_center(w);
        }
        DrawTextW(
            dc,
            wide(if editor { COMPOSE_HINT } else { "搜索" }).as_mut_ptr(),
            -1,
            &mut r,
            DT_SINGLELINE | DT_VCENTER,
        );
        RestoreDC(dc, old);
        ReleaseDC(w, dc);
    } else if (editor && matches!(msg, WM_IME_STARTCOMPOSITION | WM_IME_ENDCOMPOSITION))
        || (!editor
            && matches!(
                msg,
                WM_SETFOCUS | WM_KILLFOCUS | WM_SETTEXT | WM_CHAR | WM_CUT | WM_CLEAR
            ))
    {
        InvalidateRect(w, null(), 1);
    }
    result
}
unsafe fn apply_theme(w: HWND, night: bool) {
    use windows_sys::Win32::Graphics::Dwm::*;
    DARK.with(|v| v.set(night));
    let on = night as i32;
    DwmSetWindowAttribute(
        w,
        DWMWA_USE_IMMERSIVE_DARK_MODE as _,
        &on as *const _ as _,
        4,
    );
}
unsafe fn redraw(w: HWND) {
    InvalidateRect(w, null(), 0);
}
unsafe fn point(w: HWND, b: LPARAM, screen: bool) -> (i32, i32) {
    let mut p = POINT {
        x: b as i16 as i32,
        y: (b >> 16) as i16 as i32,
    };
    if screen {
        ScreenToClient(w, &mut p);
    }
    let dpi = GetDpiForWindow(w) as i32;
    (dip(p.x, dpi), dip(p.y, dpi))
}
unsafe fn dispatch(u: &mut App, msg: u32, a: usize, b: isize) -> Option<isize> {
    let w = u.win;
    let d = u.fonts.dpi;
    if msg == WM_APP + 1 {
        if IsWindowVisible(u.editor) != 0 {
            SetFocus(u.editor);
        }
        return Some(0);
    }
    match msg {
        WM_PAINT => {
            let mut ps = std::mem::zeroed();
            let dc = BeginPaint(w, &mut ps);
            let mut r: RECT = std::mem::zeroed();
            GetClientRect(w, &mut r);
            let dirty = ps.rcPaint;
            let width = dirty.right - dirty.left;
            let height = dirty.bottom - dirty.top;
            if width > 0 && height > 0 {
                let buffer = CreateCompatibleDC(dc);
                let bmp = CreateCompatibleBitmap(dc, width, height);
                let old = SelectObject(buffer, bmp);
                SetViewportOrgEx(buffer, -dirty.left, -dirty.top, null_mut());
                SetBkMode(buffer, TRANSPARENT as _);
                let original = SelectObject(buffer, u.fonts.handles[0]);
                let c = Canvas {
                    dc: buffer,
                    d,
                    f: u.fonts.handles.clone(),
                };
                u.layout_dirty = false;
                u.draw(&c, dip(r.right, d), dip(r.bottom, d));
                BitBlt(
                    dc, dirty.left, dirty.top, width, height, buffer, dirty.left, dirty.top,
                    SRCCOPY,
                );
                SelectObject(buffer, original);
                SelectObject(buffer, old);
                DeleteObject(bmp);
                DeleteDC(buffer);
            }
            EndPaint(w, &ps);
            if u.layout_dirty {
                redraw(w)
            }
        }
        WM_DPICHANGED => {
            let rect = &*(b as *const RECT);
            let f = Fonts::new((a & 65535) as _);
            for e in [u.search, u.editor, u.rename] {
                SendMessageW(e, WM_SETFONT, f.handles[0] as _, 1);
            }
            u.fonts = f;
            rich::defaults(u.editor);
            rich::style(u.editor);
            u.heights.clear();
            SetWindowPos(
                w,
                null_mut(),
                rect.left,
                rect.top,
                rect.right - rect.left,
                rect.bottom - rect.top,
                SWP_NOACTIVATE | SWP_NOZORDER,
            );
            redraw(w)
        }
        WM_SIZE => {
            u.picker.hide();
            redraw(w)
        }
        WM_LBUTTONDOWN | WM_RBUTTONDOWN if u.renaming.is_some() => {
            u.skip_release = !u.finish_rename(true);
            return Some(0);
        }
        WM_LBUTTONDOWN if u.tagging => return Some(0),
        WM_LBUTTONDOWN => {
            u.picker.hide();
            let (x, y) = point(w, b, false);
            u.start_selection(x, y);
            return None;
        }
        WM_CAPTURECHANGED if u.selection.as_ref().is_some_and(|s| s.dragging) => {
            u.clear_selection();
        }
        WM_MOVE | WM_ACTIVATEAPP => {
            u.picker.hide();
            return None;
        }
        x if x == WM_APP + 2 => {
            rich::style(u.editor);
            u.suggest()
        }
        card_menu::LIBRARY_CHOOSE => {
            ok(u.library_action(b));
            redraw(w);
        }
        card_menu::TAG_CHOOSE => {
            u.tag_choice(b);
            redraw(w);
        }
        card_menu::CHOOSE => {
            u.act(Act::Choose(a, b), false, false);
            redraw(w);
        }
        x if x == WM_APP + 8 => {
            if u.renaming.is_some() && GetFocus() != u.rename {
                u.finish_rename(true);
            }
        }
        WM_COMMAND if b as HWND == u.rename && u.tagging => {
            if (a >> 16) == EN_CHANGE as usize {
                redraw(w);
            }
        }
        WM_COMMAND if b as HWND == u.rename => {
            if (a >> 16) == EN_KILLFOCUS as usize && u.renaming.is_some() {
                PostMessageW(w, WM_APP + 8, 0, 0);
            }
            if (a >> 16) == EN_CHANGE as usize && !u.rename_error.is_empty() {
                u.rename_error = "";
                redraw(w);
            }
        }
        WM_COMMAND => {
            if (a >> 16) == EN_KILLFOCUS as usize {
                u.picker.hide();
            }
            if (a >> 16) == EN_CHANGE as usize {
                if b as HWND == u.editor {
                    SetTimer(w, 81, 400, None);
                    PostMessageW(w, WM_APP + 2, 0, 0);
                    InvalidateRect(u.editor, null(), 0);
                    // Only relayout the parent if the compose box can change size.
                    let text = read(u.editor);
                    let mut client: RECT = std::mem::zeroed();
                    let mut editor: RECT = std::mem::zeroed();
                    GetClientRect(w, &mut client);
                    GetWindowRect(u.editor, &mut editor);
                    if !u.editor_photo
                        && !text.contains("](slip:")
                        && editor.bottom - editor.top
                            == px(rich::height(u.editor, dip(client.bottom, d), &text), d)
                    {
                        return Some(0);
                    }
                }
                if b as HWND == u.search {
                    SetTimer(w, 85, 100, None);
                }
                redraw(w);
            }
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT => {
            let dc = a as HDC;
            let col = if b as HWND == u.rename { 0xebebeb } else { PAPER };
            let fg = INK;
            SetTextColor(dc, rgb(fg));
            SetBkColor(dc, rgb(col));
            SetDCBrushColor(dc, rgb(col));
            return Some(GetStockObject(DC_BRUSH) as _);
        }
        WM_SETCURSOR if a == w as usize && b as u16 == HTCLIENT as u16 => {
            let mut p = POINT { x: 0, y: 0 };
            GetCursorPos(&mut p);
            ScreenToClient(w, &mut p);
            let shape = match u.hit(dip(p.x, d), dip(p.y, d)) {
                Some(Act::Edit(_)) if u.zoom.is_none() && u.view != "@trash" => IDC_IBEAM,
                Some(Act::Edit(_)) => IDC_ARROW,
                Some(_) => IDC_HAND,
                None => IDC_ARROW,
            };
            SetCursor(LoadCursorW(null_mut(), shape));
            return Some(1);
        }
        WM_MOUSEMOVE => {
            let (x, y) = point(w, b, false);
            if u.drag_selection(x, y, false) {
                return Some(0);
            }
            let h = u.hit(x, y);
            if u.hover.is_none() && h.is_some() {
                let mut track = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as _,
                    dwFlags: TME_LEAVE,
                    hwndTrack: w,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut track);
            }
            u.hover_at(h);
        }
        windows_sys::Win32::UI::Controls::WM_MOUSELEAVE => u.hover_at(None),
        WM_MOUSEWHEEL if u.settings.open || u.tagging => return Some(0),
        WM_MOUSEWHEEL => {
            let (x, _) = point(w, b, true);
            if u.renaming.is_some() && x < u.left {
                return Some(0);
            }
            let diff = (a >> 16) as i16 as i32;
            if !u.picker.rows.is_empty() {
                u.picker.step(-diff.signum());
                return Some(0);
            }
            if rich::wheel(u.editor, b, diff, &mut u.wheel_delta) {
                return Some(0);
            }
            if !u.collapsed && x < u.left {
                u.side = (u.side - diff * 2 / 3).clamp(0, u.max_side)
            } else if u.editing == 0 {
                u.scroll = (u.scroll - diff).clamp(0, u.max);
                if u.more && u.scroll + 300 >= u.max {
                    u.load(true)
                }
            }
            redraw(w)
        }
        WM_LBUTTONUP | WM_LBUTTONDBLCLK | WM_RBUTTONUP => {
            if msg != WM_LBUTTONDBLCLK && std::mem::take(&mut u.skip_release) {
                return Some(0);
            }
            if msg == WM_LBUTTONDBLCLK {
                u.skip_release = true;
            }
            let (x, y) = point(w, b, false);
            if msg == WM_LBUTTONUP && u.drag_selection(x, y, true) {
                return Some(0);
            }
            u.clear_selection();
            if u.zoom.take().is_some() {
                u.focus_editor();
            } else if let Some(act) = u.hit(x, y) {
                if msg == WM_LBUTTONDBLCLK && !matches!(act, Act::Edit(_)) {
                    return Some(0);
                }
                if act == Act::Menu(0) {
                    match u.menu(&[
                        if u.pinned.contains(&u.view) {
                            "取消置顶"
                        } else {
                            "置顶标签"
                        },
                        "多选笔记",
                    ]) {
                        1 => u.act(Act::PinTag(u.view.clone()), false, false),
                        2 => u.sel = Some(BTreeSet::new()),
                        _ => {}
                    }
                } else {
                    if let (WM_LBUTTONDBLCLK, Act::Edit(id)) = (msg, &act) {
                        if u.sel.is_none() && u.view != "@trash" {
                            u.edit_note(*id, Some(y));
                        }
                    } else {
                        u.act(act, msg == WM_RBUTTONUP, false)
                    }
                }
            }
            redraw(w);
        }
        WM_SETFOCUS => {
            if IsWindowVisible(u.editor) != 0 {
                SetFocus(u.editor);
            }
        }
        WM_CLOSE => {
            if u.remember() {
                DestroyWindow(w);
            }
        }
        WM_TIMER if a == 87 => u.poll_update(),
        WM_TIMER => {
            if a == 86 {
                if u.theme_progress() >= 1.0 {
                    KillTimer(w, 86);
                    u.theme_slide = None;
                }
                u.invalidate_hover(Some(&Act::Theme(!dark())));
            }
            if a == 85 {
                u.search_now();
            }
            if a == 81 {
                KillTimer(w, 81);
                u.remember();
            }
            if a == 84 {
                KillTimer(w, 84);
                u.index();
                if u.view == "@all" && !u.searching && !u.list.is_empty() {
                    let mut sidebar = std::mem::zeroed();
                    GetClientRect(w, &mut sidebar);
                    sidebar.right = px(u.left, d);
                    InvalidateRect(w, &sidebar, 0);
                } else {
                    redraw(w);
                }
            }
            if a == 83 && u.benchmark {
                u.exercise += 1;
                match u.exercise {
                    1 => u.act(Act::Go("@all".into()), false, false),
                    2 => {
                        set(u.editor, "#coll");
                        u.suggest();
                    }
                    3 => {
                        let visible =
                            !u.picker.rows.is_empty() && IsWindowVisible(u.picker.hwnd) != 0;
                        u.accept_tag();
                        let _ = std::fs::write(
                            "tag",
                            format!("{visible} {}", read(u.editor) == "#collection "),
                        );
                        set(u.editor, "");
                    }
                    4..=12 => u.scroll = (u.scroll + 240).min(u.max),
                    13 => {
                        let t = Instant::now();
                        set(u.search, "散步 今天");
                        u.scroll = 0;
                        u.refresh();
                        let _ = std::fs::write(
                            "query",
                            format!("{} {}", t.elapsed().as_micros(), u.total),
                        );
                    }
                    14 => u.act(Act::Go("collection".into()), false, false),
                    15 => u.act(Act::Zoom("1".into()), false, false),
                    16 => {
                        u.zoom = None;
                        u.act(Act::Go("@all".into()), false, false);
                    }
                    17 => {
                        set(u.editor, "#练习/模拟\n\n**界面测试**");
                        let mut msg: MSG = std::mem::zeroed();
                        msg.wParam = VK_RETURN as _;
                        key(u, &msg);
                    }
                    18 => {
                        u.act(Act::Edit(u.notes[0].id), false, true);
                    }
                    19 => {
                        set(u.editor, "#练习/模拟\n\n更新内容");
                        u.save();
                    }
                    20 => {
                        let _ = std::fs::write("exercised", "done");
                        KillTimer(w, 83);
                    }
                    _ => {}
                }
                redraw(w);
            }
            if a == 82 && u.benchmark {
                PostMessageW(w, WM_CLOSE, 0, 0);
            }
        }
        _ => return None,
    }
    Some(0)
}
unsafe extern "system" fn wnd(w: HWND, msg: u32, a: usize, b: isize) -> isize {
    match msg {
        WM_GETMINMAXINFO => {
            let p = &mut *(b as *mut MINMAXINFO);
            let d = GetDpiForWindow(w) as i32;
            p.ptMinTrackSize = POINT {
                x: px(800, d),
                y: px(550, d),
            };
            return 0;
        }
        WM_ERASEBKGND => return 1,
        WM_DESTROY => {
            instance::unpublish(w);
            PostQuitMessage(0);
            return 0;
        }
        _ => {}
    }
    if msg == WM_APP + 1 {
        UpdateWindow(w);
    }
    let handled = UI.with(|cell| {
        let mut state = cell.try_borrow_mut().ok()?;
        dispatch(state.as_mut()?, msg, a, b)
    });
    handled.unwrap_or_else(|| DefWindowProcW(w, msg, a, b))
}
unsafe fn key(u: &mut App, msg: &MSG) -> bool {
    let ctrl = GetKeyState(VK_CONTROL as _) < 0;
    let k = msg.wParam as u16;
    if u.tagging {
        if input::composing(u.rename) || k == VK_PROCESSKEY {
            return false;
        }
        match k {
            VK_ESCAPE => u.tag_action(Act::CancelTags),
            VK_RETURN => u.tag_action(Act::ApplyTags),
            _ => return false,
        }
        redraw(u.win);
        return true;
    }
    if u.settings.open {
        if k == VK_ESCAPE {
            u.act(Act::Settings, false, false);
        }
        return true;
    }
    if u.selection.is_some() && !matches!(k, VK_CONTROL | VK_SHIFT | VK_MENU) {
        if ctrl && k == VK_C {
            if let Some(text) = u.selected_text() {
                copy_text(u.win, text);
            }
            return true;
        }
        u.clear_selection();
        if k == VK_ESCAPE {
            return true;
        }
    }
    let e = GetFocus();
    let shift = GetKeyState(VK_SHIFT as _) < 0;
    if input::composing(e) || k == VK_PROCESSKEY {
        return false;
    }
    if e == u.rename {
        match k {
            VK_RETURN | VK_TAB => {
                u.finish_rename(true);
            }
            VK_ESCAPE => {
                u.finish_rename(false);
            }
            VK_A if ctrl => {
                SendMessageW(e, EM_SETSEL, 0, -1);
            }
            _ => return false,
        }
        return true;
    }
    if !u.picker.rows.is_empty() {
        match k {
            VK_ESCAPE => {
                u.picker.hide();
                return true;
            }
            VK_UP | VK_DOWN => {
                u.picker.step(if k == VK_DOWN { 1 } else { -1 });
                return true;
            }
            VK_RETURN | VK_TAB if !shift && !ctrl => {
                u.accept_tag();
                return true;
            }
            _ => u.picker.hide(),
        }
    }
    if ctrl && k == VK_OEM_5 {
        u.act(Act::Sidebar, false, false);
        return true;
    }
    if e == u.editor && ctrl && matches!(k, VK_Z | VK_Y) {
        SendMessageW(
            e,
            if k == VK_Y {
                windows::Win32::UI::Controls::RichEdit::EM_REDO
            } else {
                windows_sys::Win32::UI::Controls::EM_UNDO
            },
            0,
            0,
        );
        SetTimer(u.win, 81, 400, None);
    } else if e == u.editor && ctrl && input::format_key(e, k, shift) {
        SetTimer(u.win, 81, 400, None);
    } else if ctrl && k == VK_N {
        let v = if u.view.starts_with('@') {
            "@all".into()
        } else {
            u.view.clone()
        };
        u.act(Act::Go(v), false, false);
    } else if k == VK_RETURN && e == u.search {
        u.search_now();
    } else if k == VK_RETURN && e == u.editor {
        if shift {
            SendMessageW(e, EM_REPLACESEL, 1, wide("\r").as_ptr() as _);
            SetTimer(u.win, 81, 400, None);
            PostMessageW(u.win, WM_APP + 2, 0, 0);
            redraw(u.win);
            return true;
        }
        if msg.lParam & (1 << 30) == 0 {
            u.save();
        }
    } else if k == VK_ESCAPE {
        if u.zoom.take().is_some() {
            u.focus_editor();
        } else if u.sel.is_some() {
            u.sel = None
        } else if e == u.search {
            u.act(Act::Clear, false, false);
        } else if u.editing > 0 {
            if u.remember() {
                u.reset()
            }
        } else if u.searching {
            u.act(Act::Clear, false, false);
        } else {
            return false;
        }
    } else if !ctrl {
        return false;
    } else if k == VK_K {
        SetFocus(u.search);
        SendMessageW(u.search, EM_SETSEL, 0, -1);
    } else if k == VK_A && (e == u.editor || e == u.search) {
        SendMessageW(e, EM_SETSEL, 0, -1);
    } else if k == VK_V && e == u.editor {
        if let Some(pic) = bitmap(u.win) {
            let Some(num) = ok(pic.png().and_then(|bytes| u.lib.db.store_image(&bytes))) else {
                return true;
            };
            let id = num.to_string();
            SetTimer(u.win, 81, 350, None);
            SendMessageW(
                e,
                EM_REPLACESEL,
                1,
                wide(&format!("\r\n![图片](slip:{id})\r\n")).as_ptr() as _,
            );
        } else {
            SendMessageW(
                e,
                windows::Win32::UI::Controls::RichEdit::EM_PASTESPECIAL,
                CF_UNICODETEXT as _,
                0,
            );
            SetTimer(u.win, 81, 400, None);
        }
    } else {
        return false;
    }
    if e == u.editor {
        rich::style(e);
    }
    redraw(u.win);
    true
}
const APP_ID: &str = "Slip.Desktop.Win32";
unsafe fn identity(w: HWND) -> windows::core::Result<()> {
    use windows::{
        core::{GUID, PROPVARIANT},
        Win32::UI::Shell::PropertiesSystem::*,
    };
    let props: IPropertyStore = SHGetPropertyStoreForWindow(windows::Win32::Foundation::HWND(w))?;
    let key = PROPERTYKEY {
        fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3),
        pid: 5,
    };
    use windows::Win32::System::{
        Com::StructuredStorage::{PropVariantChangeType, PROPVAR_CHANGE_FLAGS},
        Variant::VT_LPWSTR,
    };
    let mut id = PROPVARIANT::default();
    PropVariantChangeType(
        &mut id,
        &PROPVARIANT::from(APP_ID),
        PROPVAR_CHANGE_FLAGS(0),
        VT_LPWSTR,
    )?;
    props.SetValue(&key, &id)?;
    if props.GetValue(&key)?.to_string() != APP_ID {
        return Err(windows::core::Error::from_win32());
    }
    Ok(())
}
fn main() {
    unsafe {
        let start = Instant::now();
        // Overlap disk access with Win32 initialization. Only the UI thread uses
        // the connection after the handoff, and the lock stays with the library.
        let opening = std::thread::spawn(|| {
            let config = run_config()?;
            let lib = Library::open(&config.dir);
            Ok::<_, anyhow::Error>((config, lib))
        });
        let _ = windows::Win32::System::Com::CoInitializeEx(
            None,
            windows::Win32::System::Com::COINIT_APARTMENTTHREADED,
        );
        let process_id_ok = SetCurrentProcessExplicitAppUserModelID(wide(APP_ID).as_ptr()) >= 0;
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let m = GetModuleHandleW(null());
        let name = wide(instance::CLASS);
        let wc = WNDCLASSW {
            style: CS_DBLCLKS,
            hInstance: m,
            lpfnWndProc: Some(wnd),
            hIcon: LoadIconW(m, 1 as _),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: name.as_ptr(),
            ..std::mem::zeroed()
        };
        assert!(RegisterClassW(&wc) != 0);
        let dpi = GetDpiForSystem() as i32;
        let k = |v| px(v, dpi);
        let mut area: RECT = std::mem::zeroed();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut area as *mut _ as _, 0);
        let style = WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN;
        let mut r = RECT {
            left: 0,
            top: 0,
            right: k(1180),
            bottom: k(780),
        };
        AdjustWindowRectExForDpi(&mut r, style, 0, 0, dpi as _);
        let ww = (r.right - r.left).min(area.right - area.left);
        let hh = (r.bottom - r.top).min(area.bottom - area.top);
        let w = CreateWindowExW(
            0,
            name.as_ptr(),
            wide("轻笺 · Slip").as_ptr(),
            style,
            (area.left + area.right - ww) / 2,
            (area.top + area.bottom - hh) / 2,
            ww,
            hh,
            null_mut(),
            null_mut(),
            m,
            null(),
        );
        assert!(!w.is_null());
        let window_id_ok = identity(w).is_ok();
        SendMessageW(
            w,
            WM_SETICON,
            ICON_SMALL as _,
            LoadImageW(m, 1 as _, IMAGE_ICON, k(16), k(16), LR_SHARED) as _,
        );
        rich::load();
        let (config, lib) = match opening.join().unwrap() {
            Ok((config, Ok(lib))) => (config, lib),
            Ok((config, Err(e)))
                if matches!(
                    e.downcast_ref::<std::fs::TryLockError>(),
                    Some(std::fs::TryLockError::WouldBlock)
                ) =>
            {
                let toggle = std::env::args_os().skip(1).any(|arg| arg == "--toggle");
                if !instance::activate(&config.dir, toggle) {
                    alert("笔记库正在使用中。请先关闭其他轻笺窗口。");
                }
                return;
            }
            Ok((_, Err(e))) | Err(e) => {
                alert(e);
                return;
            }
        };
        if config.measure {
            SetWindowTextW(w, wide("轻笺 · Slip 性能测试").as_ptr());
        }
        let mut app = App::init(w, lib);
        app.benchmark = config.measure;
        let editor = app.editor;
        UI.with(|cell| *cell.borrow_mut() = Some(app));
        use windows_sys::Win32::Graphics::Dwm::{
            DwmSetWindowAttribute, DWMWA_TRANSITIONS_FORCEDISABLED,
        };
        let transitions = |disabled: i32| {
            DwmSetWindowAttribute(
                w,
                DWMWA_TRANSITIONS_FORCEDISABLED as _,
                &disabled as *const _ as _,
                4,
            )
        };
        transitions(1);
        ShowWindow(w, SW_SHOWNORMAL);
        // Windows can override the first ShowWindow with a launcher's SW_HIDE.
        // Slip has no tray icon, so it must always start with a usable window.
        if IsWindowVisible(w) == 0 || IsIconic(w) != 0 {
            ShowWindow(w, SW_RESTORE);
        }
        transitions(0);
        UpdateWindow(w);
        if !config.measure && GetForegroundWindow() != w {
            SetForegroundWindow(w);
        }
        SetFocus(editor);
        instance::publish(w, &config.dir);
        update::ready();
        SetTimer(w, 84, 1, None);
        if config.measure {
            probe(w, editor, start);
            let _ = std::fs::write(
                "identity",
                format!("{} {} {}", process_id_ok, window_id_ok, !wc.hIcon.is_null()),
            );
        }
        let mut msg = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if msg.message == WM_LBUTTONDOWN && msg.hwnd != w {
                UI.with(|cell| {
                    if let Some(u) = cell.borrow_mut().as_mut() {
                        u.clear_selection();
                        if msg.hwnd != u.picker.hwnd {
                            u.picker.hide();
                        }
                    }
                });
            }
            if msg.message == WM_MOUSEWHEEL && msg.hwnd != w && GetAncestor(msg.hwnd, GA_ROOT) == w
            {
                SendMessageW(w, WM_MOUSEWHEEL, msg.wParam, msg.lParam);
                continue;
            }
            if msg.message == WM_KEYDOWN
                && GetAncestor(msg.hwnd, GA_ROOT) == w
                && UI.with(|cell| key(cell.borrow_mut().as_mut().unwrap(), &msg))
            {
                rich::fit_caret(editor);
                continue;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
            if matches!(
                msg.message,
                WM_PAINT
                    | WM_CHAR
                    | WM_KEYUP
                    | WM_KEYDOWN
                    | WM_LBUTTONUP
                    | WM_LBUTTONDOWN
                    | WM_IME_ENDCOMPOSITION
                    | WM_SETFOCUS
                    | WM_TIMER
                    | WM_PASTE
                    | WM_IME_COMPOSITION
            ) || msg.message == WM_APP + 2
            {
                rich::fit_caret(editor);
            }
        }
        let restart = UI.with(|cell| cell.borrow_mut().take().and_then(|u| u.settings.restart));
        if let Some(r) = restart {
            if let Err(e) = r.restart() {
                alert(e);
            }
        }
    }
}
