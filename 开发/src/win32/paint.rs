use super::*;
pub const BODY_FACE: &str = "Microsoft YaHei UI";
pub const BODY_SIZE: i32 = 14;
pub const WHITE: u32 = 0xffffff;
pub const GRAY: u32 = 0x717c84;
pub const BG: u32 = 0xf5f6f7;
pub const GREEN: u32 = 0x2dcc80;
pub const BLUE: u32 = 0x416cca;
pub const INK: u32 = 0x242d31;
// White glyphs on accent backgrounds stay white in both themes.
pub const PAPER: u32 = 0x1000000;
thread_local! {pub static DARK:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
pub fn dark() -> bool {
    DARK.with(|v| v.get())
}
pub fn rgb(v: u32) -> u32 {
    let v = if dark() {
        match v {
            PAPER => 0x25282d,
            BG => 0x181b20,
            INK => 0xe5e8ee,
            GRAY => 0xa2a9b5,
            BLUE => 0x94b0ff,
            0xdcf3e9 => 0x204537,
            0x087957 => 0x83e3ba,
            GREEN => 0x219b69,
            0x171717 | 0x202020 | 0x222222 => 0xf1f3f6,
            0xebebeb | 0xf4f4f4 => 0x30343b,
            0xe2e2e2 | 0xe5e5e5 | 0xe6e6e6 | 0xe7e7e7 | 0xe9e9e9 => 0x444953,
            0xeaeaea | 0xeeeeee | 0xf3f3f3 => 0x343941,
            0xedf2ff | 0xe9efff => 0x303e5a,
            0xf7e4ac => 0x745724,
            0xa2a2a2 => 0x505962,
            0xff5050 => 0xff8080,
            0xc1e8d3 => 0x254c42,
            0x8ddab3 => 0x286950,
            0x3ecc88 => 0x36ba84,
            _ => v,
        }
    } else if v == PAPER {
        WHITE
    } else {
        v
    };
    v.swap_bytes() >> 8
}
pub fn px(n: i32, d: i32) -> i32 {
    (n as f64 * d as f64 / 96.).round() as i32
}
pub fn dip(n: i32, d: i32) -> i32 {
    (n as f64 * 96. / d as f64).round() as i32
}
pub struct Fonts {
    pub dpi: i32,
    pub handles: Vec<HFONT>,
}
impl Fonts {
    pub unsafe fn new(dpi: i32) -> Self {
        let handles = [
            (BODY_SIZE, 400),
            (12, 400),
            (17, 700),
            (23, 600),
            (11, 600),
            (14, 700),
            (18, 700),
            (13, 400),
            (18, 600),
            (12, 400),
            (14, 400),
            (14, 400),
            (16, 700),
            (15, 700),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (size, weight))| {
            CreateFontW(
                -px(size, dpi),
                0,
                0,
                0,
                weight,
                (i == 10) as _,
                0,
                (i == 11) as _,
                1,
                0,
                0,
                5,
                0,
                wide(if matches!(i, 3 | 4 | 8 | 9) {
                    "Segoe UI"
                } else if i == 7 {
                    "Consolas"
                } else {
                    BODY_FACE
                })
                .as_ptr(),
            )
        })
        .collect();
        Self { dpi, handles }
    }
}
impl Drop for Fonts {
    fn drop(&mut self) {
        for &f in &self.handles {
            unsafe {
                DeleteObject(f);
            }
        }
    }
}
pub struct Canvas {
    pub dc: HDC,
    pub d: i32,
    pub f: Vec<HFONT>,
}
impl Canvas {
    pub fn k(&self, i: i32) -> i32 {
        px(i, self.d)
    }
    pub unsafe fn rect(&self, x: i32, y: i32, w: i32, h: i32, r: i32, c: u32) {
        let b = CreateSolidBrush(rgb(c));
        let old = SelectObject(self.dc, b);
        let pen = SelectObject(self.dc, GetStockObject(NULL_PEN));
        let a = self.k(x);
        let t = self.k(y);
        let right = self.k(x + w);
        let bottom = self.k(y + h);
        if r > 0 {
            RoundRect(
                self.dc,
                a,
                t,
                right + 1,
                bottom + 1,
                self.k(r * 2),
                self.k(r * 2),
            );
        } else {
            FillRect(
                self.dc,
                &RECT {
                    left: a,
                    top: t,
                    right,
                    bottom,
                },
                b,
            );
        }
        SelectObject(self.dc, old);
        SelectObject(self.dc, pen);
        DeleteObject(b);
    }
    pub unsafe fn poly(&self, x: i32, y: i32, pts: &[(i32, i32)], c: u32, fill: bool) {
        let v: Vec<_> = pts
            .iter()
            .map(|(a, b)| POINT {
                x: self.k(x + a),
                y: self.k(y + b),
            })
            .collect();
        let b = CreateSolidBrush(rgb(c));
        let pen = CreatePen(PS_SOLID, self.k(2), rgb(c));
        let bp = SelectObject(self.dc, b);
        let pp = SelectObject(self.dc, if fill { GetStockObject(NULL_PEN) } else { pen });
        if fill {
            Polygon(self.dc, v.as_ptr(), v.len() as _);
        } else {
            Polyline(self.dc, v.as_ptr(), v.len() as _);
        }
        SelectObject(self.dc, pp);
        SelectObject(self.dc, bp);
        DeleteObject(pen);
        DeleteObject(b);
    }
    pub unsafe fn width(&self, s: &str, font: usize) -> i32 {
        SelectObject(self.dc, self.f[font]);
        let t = wide(s);
        let mut size = SIZE { cx: 0, cy: 0 };
        GetTextExtentPoint32W(self.dc, t.as_ptr(), (t.len() - 1) as _, &mut size);
        dip(size.cx, self.d)
    }
    pub unsafe fn text(&self, x: i32, cy: i32, s: &str, font: usize, c: u32) {
        SelectObject(self.dc, self.f[font]);
        SetTextColor(self.dc, rgb(c));
        let mut bounds = RECT {
            left: self.k(x),
            right: self.k(x + 6000),
            top: self.k(cy - 14),
            bottom: self.k(cy + 14),
        };
        DrawTextW(
            self.dc,
            wide(s).as_ptr(),
            -1,
            &mut bounds,
            DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
        );
    }
    pub unsafe fn img(&self, x: i32, y: i32, w: i32, h: i32, b: Option<&Photo>) {
        if let Some(b) = b {
            let src = CreateCompatibleDC(self.dc);
            let old = SelectObject(src, b.handle);
            SetStretchBltMode(self.dc, HALFTONE);
            SetBrushOrgEx(self.dc, 0, 0, null_mut());
            StretchBlt(
                self.dc,
                self.k(x),
                self.k(y),
                self.k(w),
                self.k(h),
                src,
                0,
                0,
                b.w,
                b.h,
                SRCCOPY,
            );
            SelectObject(src, old);
            DeleteDC(src);
        } else {
            self.text(x, y + 14, "图片不可用", 1, GRAY);
        }
    }
}
pub struct Photo {
    pub handle: HBITMAP,
    pub w: i32,
    pub h: i32,
}
impl Drop for Photo {
    fn drop(&mut self) {
        unsafe {
            DeleteObject(self.handle);
        }
    }
}
pub unsafe fn bitmap(hwnd: HWND) -> Option<Photo> {
    if IsClipboardFormatAvailable(CF_BITMAP as u32) == 0 || OpenClipboard(hwnd) == 0 {
        return None;
    }
    let src = GetClipboardData(CF_BITMAP as u32);
    let b = if src.is_null() {
        null_mut()
    } else {
        CopyImage(src, IMAGE_BITMAP, 0, 0, LR_CREATEDIBSECTION)
    };
    CloseClipboard();
    if b.is_null() {
        return None;
    }
    let mut info: BITMAP = std::mem::zeroed();
    GetObjectW(
        b,
        std::mem::size_of::<BITMAP>() as _,
        &mut info as *mut _ as _,
    );
    if info.bmWidth <= 0 || info.bmHeight <= 0 {
        DeleteObject(b);
        return None;
    }
    Some(Photo {
        handle: b,
        w: info.bmWidth,
        h: info.bmHeight,
    })
}
pub unsafe fn copy_text(hwnd: HWND, s: &str) {
    if OpenClipboard(hwnd) == 0 {
        return;
    }
    let data = wide(s);
    let mem = GlobalAlloc(GMEM_MOVEABLE, data.len() * 2);
    if !mem.is_null() {
        let ptr = GlobalLock(mem);
        if !ptr.is_null() {
            std::ptr::copy_nonoverlapping(data.as_ptr(), ptr as *mut u16, data.len());
            GlobalUnlock(mem);
            EmptyClipboard();
            if SetClipboardData(CF_UNICODETEXT as _, mem).is_null() {
                GlobalFree(mem);
            }
        } else {
            GlobalFree(mem);
        }
    }
    CloseClipboard();
}

pub(super) fn header(w: i32, h: i32) -> BITMAPINFO {
    let mut bi: BITMAPINFO = unsafe { std::mem::zeroed() };
    bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as _;
    bi.bmiHeader.biWidth = w;
    bi.bmiHeader.biHeight = -h;
    bi.bmiHeader.biPlanes = 1;
    bi.bmiHeader.biBitCount = 32;
    bi
}
impl Photo {
    pub unsafe fn png(&self) -> anyhow::Result<Vec<u8>> {
        anyhow::ensure!(self.w as i64 * self.h as i64 <= 32_000_000, "图片过大");
        let mut rgba = image::RgbaImage::new(self.w as _, self.h as _);
        let dc = CreateCompatibleDC(null_mut());
        anyhow::ensure!(!dc.is_null(), "无法读取位图");
        let lines = GetDIBits(
            dc,
            self.handle,
            0,
            self.h as _,
            rgba.as_mut_ptr().cast(),
            &mut header(self.w, self.h),
            DIB_RGB_COLORS,
        );
        DeleteDC(dc);
        anyhow::ensure!(lines == self.h, "图片读取不完整");
        for pix in rgba.chunks_exact_mut(4) {
            pix.swap(0, 2);
            pix[3] = 255;
        }
        let mut out = Vec::new();
        rgba.write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)?;
        Ok(out)
    }
    pub unsafe fn decode(bytes: &[u8], big: bool) -> anyhow::Result<Self> {
        let im = image::load_from_memory(bytes)?;
        let (mw, mh) = if big { (2048, 1536) } else { (900, 600) };
        let mut pixels = if im.width() > mw || im.height() > mh {
            im.thumbnail(mw, mh)
        } else {
            im
        }
        .into_rgba8();
        let (w, h) = (pixels.width() as i32, pixels.height() as i32);
        for p in pixels.chunks_exact_mut(4) {
            p.swap(0, 2);
            let a = p[3] as u32;
            for v in &mut p[..3] {
                *v = (255 - (255 - *v as u32) * a / 255) as u8;
            }
        }
        let mut bits = null_mut();
        let handle = CreateDIBSection(
            null_mut(),
            &header(w, h),
            DIB_RGB_COLORS,
            &mut bits,
            null_mut(),
            0,
        );
        anyhow::ensure!(!handle.is_null(), "无法创建位图");
        std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits.cast(), pixels.len());
        Ok(Self { handle, w, h })
    }
}
impl App {
    pub unsafe fn ensure_pic(&mut self, id: &str) -> bool {
        if self.pics.contains_key(id) {
            return true;
        }
        let Ok(key) = id.parse::<i64>() else {
            return false;
        };
        let big = self.zoom.as_deref() == Some(id);
        let Ok(pic) = self.lib.db.image(key).and_then(|b| Photo::decode(&b, big)) else {
            return false;
        };
        if self.pics.len() >= 8 {
            self.pics.clear();
        }
        self.pics.insert(id.into(), pic);
        true
    }
}
