use super::*;
const WIDTH: i32 = 164;
const HEIGHT: i32 = 220;
pub const TAG_CHOOSE: u32 = WM_APP + 7;
pub const CHOOSE: u32 = WM_APP + 3;
pub const LIBRARY_CHOOSE: u32 = WM_APP + 4;
struct Menu {
    owner: HWND,
    target: Act,
    labels: Vec<&'static str>,
    hover: i32,
    fonts: Fonts,
}
fn row_top(library: bool, tag: bool, i: i32) -> i32 {
    if tag {
        5 + 35 * i + if i == 2 { 8 } else { 0 }
    } else if library {
        6 + 36 * i + if i == 3 { 8 } else { 0 }
    } else {
        5 + 35 * i
    }
}
fn size(library: bool, tag: bool) -> (i32, i32) {
    if tag {
        (WIDTH, 123)
    } else if library {
        (212, 164)
    } else {
        (WIDTH, HEIGHT)
    }
}
unsafe fn library_icon(c: &Canvas, i: usize, y: i32) {
    let color = if dark() { 0xb6bdc9 } else { 0x666f79 };
    let line = |points: &[(i32, i32)]| c.poly(24, y, points, color, false);
    match i {
        0 => {
            line(&[(0, -8), (0, 2)]);
            line(&[(-4, -2), (0, 2), (4, -2)]);
            line(&[(-7, 2), (-7, 7), (7, 7), (7, 2)]);
        }
        1 => {
            line(&[(-7, -7), (-7, -2), (-2, -2)]);
            line(&[
                (-7, -2),
                (-5, -5),
                (-2, -7),
                (2, -7),
                (5, -5),
                (7, -2),
                (7, 2),
                (5, 5),
                (2, 7),
                (-2, 7),
                (-5, 5),
            ]);
            line(&[(0, -4), (0, 0), (3, 2)]);
        }
        2 => {
            line(&[(-2, -7), (-7, -7), (-7, 7), (5, 7), (5, 3)]);
            line(&[(-2, 2), (7, -7)]);
            line(&[(1, -7), (7, -7), (7, -1)]);
        }
        _ => line(&[
            (-8, -6),
            (-2, -6),
            (1, -3),
            (8, -3),
            (8, 6),
            (-8, 6),
            (-8, -6),
        ]),
    }
}
impl Menu {
    unsafe fn paint(&self, dc: HDC) {
        let c = Canvas {
            dc,
            d: self.fonts.dpi,
            f: self.fonts.handles.clone(),
        };
        SetBkMode(dc, TRANSPARENT as _);
        let library = self.target == Act::Library;
        let tag = matches!(self.target, Act::TagMenu(..));
        let (width, height) = size(library, tag);
        c.rect(0, 0, width, height, 0, PAPER);
        if library {
            c.rect(15, 117, width - 30, 1, 0, 0xe9e9e9);
        }
        if tag {
            c.rect(15, 79, width - 30, 1, 0, 0xe9e9e9);
        }
        for (i, label) in self.labels.iter().enumerate() {
            let y = row_top(library, tag, i as i32);
            if self.hover == i as i32 {
                c.rect(5, y, width - 10, 34, 7, 0xf3f3f3);
            }
            if library {
                library_icon(&c, i, y + 17);
            } else if tag {
                let line = |pts: &[(i32, i32)]| {
                    c.poly(23, y + 17, pts, if i == 2 { 0xff5050 } else { INK }, false)
                };
                match i {
                    0 => {
                        line(&[
                            (-4, -7),
                            (4, -7),
                            (3, -1),
                            (6, 3),
                            (-6, 3),
                            (-3, -1),
                            (-4, -7),
                        ]);
                        line(&[(0, 3), (0, 8)]);
                    }
                    1 => {
                        line(&[(-7, 6), (-6, 2), (4, -8), (7, -5), (-3, 5), (-7, 6)]);
                        line(&[(0, 6), (7, 6)]);
                    }
                    _ => {
                        line(&[(-7, -4), (7, -4)]);
                        line(&[(-2, -7), (2, -7)]);
                        line(&[(-5, -4), (-4, 7), (4, 7), (5, -4)]);
                    }
                }
            }
            c.text(
                if library || tag { 42 } else { 18 },
                y + 17,
                label,
                0,
                if i == 5 || tag && i == 2 {
                    0xff5050
                } else {
                    INK
                },
            );
        }
    }
    fn row(&self, x: i32, y: i32) -> i32 {
        let library = self.target == Act::Library;
        let tag = matches!(self.target, Act::TagMenu(..));
        if !(0..size(library, tag).0).contains(&x) {
            return -1;
        }
        (0..self.labels.len() as i32)
            .find(|&i| {
                let top = row_top(library, tag, i);
                (top..top + 35).contains(&y)
            })
            .unwrap_or(-1)
    }
}
unsafe extern "system" fn proc(w: HWND, msg: u32, a: usize, b: isize) -> isize {
    let ptr = GetWindowLongPtrW(w, GWLP_USERDATA) as *mut Menu;
    if ptr.is_null() {
        return DefWindowProcW(w, msg, a, b);
    }
    let mut choice = -1;
    match msg {
        WM_PAINT => {
            let mut ps = std::mem::zeroed();
            let dc = BeginPaint(w, &mut ps);
            (*ptr).paint(dc);
            EndPaint(w, &ps);
            return 0;
        }
        WM_ERASEBKGND => return 1,
        WM_NCDESTROY => {
            SetWindowLongPtrW(w, GWLP_USERDATA, 0);
            drop(Box::from_raw(ptr));
        }
        WM_KILLFOCUS | WM_CANCELMODE => {
            DestroyWindow(w);
            return 0;
        }
        WM_MOUSEMOVE | WM_LBUTTONUP | 0x02a3 => {
            let (x, y) = point(w, b, false);
            let i = if msg == 0x02a3 { -1 } else { (*ptr).row(x, y) };
            if msg == WM_LBUTTONUP {
                choice = i;
            } else {
                if (*ptr).hover != i {
                    (*ptr).hover = i;
                    redraw(w);
                }
                if msg == WM_MOUSEMOVE {
                    let mut track = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as _,
                        dwFlags: TME_LEAVE,
                        hwndTrack: w,
                        dwHoverTime: 0,
                    };
                    TrackMouseEvent(&mut track);
                }
                return 0;
            }
        }
        WM_KEYDOWN => match a as u16 {
            VK_ESCAPE => {
                DestroyWindow(w);
                return 0;
            }
            VK_RETURN => choice = (*ptr).hover,
            VK_UP | VK_DOWN => {
                let i = (*ptr).hover;
                let count = (*ptr).labels.len() as i32;
                (*ptr).hover = if a as u16 == VK_DOWN {
                    (i + 1) % count
                } else if i <= 0 {
                    count - 1
                } else {
                    i - 1
                };
                redraw(w);
                return 0;
            }
            _ => return 0,
        },
        _ => {}
    }
    if choice >= 0 {
        let (msg, id) = match &(*ptr).target {
            Act::Menu(id) => (CHOOSE, *id),
            Act::TagMenu(..) => (TAG_CHOOSE, 0),
            _ => (LIBRARY_CHOOSE, 0),
        };
        PostMessageW((*ptr).owner, msg, id, choice as isize + 1);
        DestroyWindow(w);
        return 0;
    }
    DefWindowProcW(w, msg, a, b)
}
impl App {
    pub unsafe fn card_menu(&self, id: usize, labels: [&'static str; 6]) {
        self.popup(Act::Menu(id), labels.to_vec());
    }
    pub unsafe fn library_menu(&self) {
        self.popup(
            Act::Library,
            vec![
                "立即备份…",
                "从备份恢复…",
                "导出全部 Markdown…",
                "查看数据目录",
            ],
        );
    }
    unsafe fn popup(&self, target: Act, labels: Vec<&'static str>) {
        let tag = matches!(target, Act::TagMenu(..));
        let (width, height) = size(target == Act::Library, tag);
        let Some(Hit(x, y, ww, hh, _)) = self.hits.iter().find(|h| h.4 == target) else {
            return;
        };
        let d = self.fonts.dpi;
        let mut rc = std::mem::zeroed();
        GetClientRect(self.win, &mut rc);
        let top = if px(y + hh + height, d) > rc.bottom {
            y - height
        } else {
            y + hh + if target == Act::Library { 2 } else { -4 }
        };
        let mut p = POINT {
            x: px(
                (x + ww - width - if target == Act::Library { 0 } else { 10 }).max(0),
                d,
            ),
            y: px(top.max(0), d),
        };
        ClientToScreen(self.win, &mut p);
        let class = wide("SlipCardActions");
        let m = GetModuleHandleW(null());
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: m,
            lpszClassName: class.as_ptr(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            style: CS_DROPSHADOW,
            ..std::mem::zeroed()
        });
        let (width, height, r) = (px(width, d), px(height, d), px(24, d));
        let w = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            class.as_ptr(),
            null(),
            WS_POPUP,
            p.x,
            p.y,
            width,
            height,
            self.win,
            null_mut(),
            m,
            null(),
        );
        if w.is_null() {
            return;
        }
        let menu = Box::new(Menu {
            owner: self.win,
            target,
            labels,
            hover: -1,
            fonts: Fonts::new(d),
        });
        SetWindowLongPtrW(w, GWLP_USERDATA, Box::into_raw(menu) as _);
        SetWindowRgn(w, CreateRoundRectRgn(0, 0, width + 1, height + 1, r, r), 1);
        ShowWindow(w, SW_SHOW);
        SetFocus(w);
    }
}
unsafe extern "system" fn rename_proc(w: HWND, msg: u32, a: usize, b: isize) -> isize {
    match msg {
        WM_INITDIALOG => {
            SetWindowLongPtrW(w, GWLP_USERDATA, b);
            let edit = GetDlgItem(w, 1001);
            set(edit, &*(b as *const String));
            SendMessageW(edit, EM_SETSEL, 0, -1);
            1
        }
        WM_COMMAND if matches!(a & 0xffff, 1 | 2) => {
            let id = a & 0xffff;
            if id == 1 {
                let text = read(GetDlgItem(w, 1001));
                let name = text.trim();
                if name.is_empty() || !name.chars().all(|c| notes::word(c) && c != '/') {
                    MessageBoxW(
                        w,
                        wide("请输入单级名称，可用文字、数字、下划线和短横线。").as_ptr(),
                        wide("重命名标签").as_ptr(),
                        MB_OK,
                    );
                    return 1;
                }
                *(GetWindowLongPtrW(w, GWLP_USERDATA) as *mut String) = name.to_owned();
            }
            EndDialog(w, id as isize);
            1
        }
        _ => 0,
    }
}

impl App {
    pub unsafe fn tag_menu(&mut self, tag: &str, pin: bool) {
        self.menu_tag = tag.into();
        self.popup(
            Act::TagMenu(tag.into(), pin),
            vec![
                if self.pinned.contains(tag) {
                    "取消置顶"
                } else {
                    "置顶"
                },
                "重命名",
                "删除标签",
            ],
        );
    }
    pub unsafe fn tag_choice(&mut self, choice: isize) {
        let old = std::mem::take(&mut self.menu_tag);
        let Some(&count) = self.tags.get(&old) else {
            return;
        };
        if choice == 1 {
            self.act(Act::PinTag(old), false, false);
            return;
        }
        let new = if choice == 2 {
            let mut name = old.rsplit('/').next().unwrap().to_owned();
            let answer = DialogBoxParamW(
                GetModuleHandleW(null()),
                101 as _,
                self.win,
                Some(rename_proc),
                &mut name as *mut String as isize,
            );
            if answer == -1 {
                alert("无法打开重命名窗口");
            }
            if answer != 1 {
                return;
            }
            if let Some((parent, _)) = old.rsplit_once('/') {
                name = format!("{parent}/{name}");
            }
            if name == old {
                return;
            }
            Some(name)
        } else {
            let question = format!("从 {count} 条笔记中移除 #{old}？\n\n保留笔记及其他内容。子标签将提升一级，与同名标签合并。");
            if MessageBoxW(
                self.win,
                wide(&question).as_ptr(),
                wide("删除标签").as_ptr(),
                MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING,
            ) != IDYES
            {
                return;
            }
            None
        };
        if !self.remember() || ok(self.lib.db.change_tag(&old, new.as_deref())).is_none() {
            return;
        }
        self.view =
            notes::change_path(&self.view, &old, new.as_deref()).unwrap_or_else(|| "@all".into());
        self.fold = self
            .fold
            .iter()
            .filter_map(|p| notes::change_path(p, &old, new.as_deref()))
            .collect();
        self.sel = None;
        self.hover = None;
        self.index();
        if self.editing != 0 {
            let text = read(self.editor);
            if let Some(updated) = ok(notes::change_body(&text, &old, new.as_deref())) {
                if text != updated {
                    set(self.editor, &updated);
                }
            }
            self.refresh();
        } else {
            self.reset();
        }
    }
}
