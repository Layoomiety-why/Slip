use super::*;
const WIDTH: i32 = 164;
const HEIGHT: i32 = 220;
pub const CHOOSE: u32 = WM_APP + 3;
struct Menu {
    owner: HWND,
    id: usize,
    labels: [&'static str; 6],
    hover: i32,
    fonts: Fonts,
}
impl Menu {
    unsafe fn paint(&self, dc: HDC) {
        let c = Canvas {
            dc,
            d: self.fonts.dpi,
            f: self.fonts.handles.clone(),
        };
        SetBkMode(dc, TRANSPARENT as _);
        c.rect(0, 0, WIDTH, HEIGHT, 0, WHITE);
        for (i, label) in self.labels.iter().enumerate() {
            let y = 5 + i as i32 * 35;
            if self.hover == i as i32 {
                c.rect(5, y, 154, 34, 7, 0xf3f3f3);
            }
            c.text(18, y + 17, label, 0, if i == 5 { 0xff5050 } else { INK });
        }
    }
}
fn row(x: i32, y: i32) -> i32 {
    if (0..WIDTH).contains(&x) && (5..HEIGHT - 5).contains(&y) {
        (y - 5) / 35
    } else {
        -1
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
            let i = if msg == 0x02a3 { -1 } else { row(x, y) };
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
                (*ptr).hover = if a as u16 == VK_DOWN {
                    (i + 1) % 6
                } else if i <= 0 {
                    5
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
        PostMessageW((*ptr).owner, CHOOSE, (*ptr).id, choice as isize + 1);
        DestroyWindow(w);
        return 0;
    }
    DefWindowProcW(w, msg, a, b)
}
impl App {
    pub unsafe fn card_menu(&self, id: usize, labels: [&'static str; 6]) {
        let Some(Hit(x, y, ww, hh, _)) = self.hits.iter().find(|h| h.4 == Act::Menu(id)) else {
            return;
        };
        let d = self.fonts.dpi;
        let mut rc = std::mem::zeroed();
        GetClientRect(self.win, &mut rc);
        let top = if px(y + hh + HEIGHT, d) > rc.bottom {
            y - HEIGHT
        } else {
            y + hh - 4
        };
        let mut p = POINT {
            x: px((x + ww - WIDTH - 10).max(0), d),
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
        let (width, height, r) = (px(WIDTH, d), px(HEIGHT, d), px(24, d));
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
            id,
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
