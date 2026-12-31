use super::*;
use update::State;
impl App {
    pub unsafe fn gear(&mut self, c: &Canvas, h: i32) {
        let y = h - 36;
        if self.hover == Some(Act::Settings) {
            c.rect(14, y - 17, 36, 34, 8, 0xebebeb);
        }
        let font = CreateFontW(
            -c.k(19),
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            1,
            0,
            0,
            5,
            0,
            wide("Segoe MDL2 Assets").as_ptr(),
        );
        let old = SelectObject(c.dc, font);
        SetTextColor(c.dc, rgb(INK));
        let mut r = RECT {
            left: c.k(14),
            right: c.k(50),
            top: c.k(y - 17),
            bottom: c.k(y + 17),
        };
        DrawTextW(
            c.dc,
            wide("\u{e713}").as_mut_ptr(),
            1,
            &mut r,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        SelectObject(c.dc, old);
        DeleteObject(font);
        self.hits.push(Hit(14, y - 17, 36, 34, Act::Settings));
    }
    pub unsafe fn about(&mut self, c: &Canvas, w: i32, h: i32) {
        self.hits.clear();
        let shade = CreateCompatibleDC(c.dc);
        let pixel = CreateCompatibleBitmap(c.dc, 1, 1);
        let old = SelectObject(shade, pixel);
        PatBlt(shade, 0, 0, 1, 1, BLACKNESS);
        AlphaBlend(
            c.dc,
            0,
            0,
            c.k(w),
            c.k(h),
            shade,
            0,
            0,
            1,
            1,
            BLENDFUNCTION {
                BlendOp: 0,
                BlendFlags: 0,
                SourceConstantAlpha: 96,
                AlphaFormat: 0,
            },
        );
        SelectObject(shade, old);
        DeleteObject(pixel);
        DeleteDC(shade);
        let (x, y) = ((w - 674) / 2, (h - 434) / 2);
        c.rect(x, y, 674, 434, 18, BG);
        c.rect(x, y, 152, 434, 18, if dark() { 0x202329 } else { 0xf2f3f4 });
        c.rect(
            x + 125,
            y,
            27,
            434,
            0,
            if dark() { 0x202329 } else { 0xf2f3f4 },
        );
        c.text(x + 24, y + 34, "设置", 0, INK);
        c.rect(x + 13, y + 65, 126, 39, 8, GREEN);
        c.text(x + 31, y + 84, "ⓘ   关于", 5, WHITE);
        c.text(x + 178, y + 34, "关于", 2, INK);
        c.text(x + 637, y + 31, "×", 6, GRAY);
        self.hits.push(Hit(x + 626, y + 13, 36, 36, Act::Settings));
        let center = x + 413;
        let icon = LoadImageW(
            GetModuleHandleW(null()),
            1 as _,
            IMAGE_ICON,
            c.k(56),
            c.k(56),
            LR_SHARED,
        );
        DrawIconEx(
            c.dc,
            c.k(center - 28),
            c.k(y + 62),
            icon,
            c.k(56),
            c.k(56),
            0,
            null_mut(),
            DI_NORMAL,
        );
        let centered = |s: &str, dy, f, col| c.text(center - c.width(s, f) / 2, y + dy, s, f, col);
        centered("轻笺 · Slip", 141, 2, INK);
        centered(concat!("v", env!("CARGO_PKG_VERSION")), 166, 1, GRAY);
        let l = x + 176;
        c.rect(l, y + 197, 474, 185, 12, PAPER);
        for (dy, name) in [(227, "软件更新"), (289, "GitHub 仓库"), (351, "更新日志")] {
            c.text(l + 20, y + dy, name, 0, INK);
            if dy < 350 {
                c.rect(l + 20, y + dy + 31, 434, 1, 0, 0xeeeeee);
            }
            if dy != 227 {
                let act = Act::Website(dy == 351);
                c.text(
                    l + 454 - c.width("查看 ↗", 0),
                    y + dy,
                    "查看 ↗",
                    0,
                    if self.hover == Some(act.clone()) {
                        GREEN
                    } else {
                        INK
                    },
                );
                self.hits.push(Hit(l, y + dy - 29, 474, 59, act));
            }
        }
        let (status, label) = match &self.settings.state {
            State::Idle => ("".into(), "检查更新"),
            State::Checking => ("正在检查更新…".into(), ""),
            State::Latest => ("已是最新版本".into(), "重新检查"),
            State::Available(r) => (format!("发现新版本 {}", r.tag), "立即更新"),
            State::Downloading(0, 0) => ("正在连接下载服务器…".into(), ""),
            State::Downloading(n, speed) => {
                let rate = if *speed >= 1024 * 1024 {
                    format!("{:.1} MB/s", *speed as f64 / 1048576.0)
                } else {
                    format!("{:.1} KB/s", *speed as f64 / 1024.0)
                };
                (format!("正在下载  {n}%   {rate}"), "")
            }
            State::Retrying(n) => (format!("连接中断，正在重试  {n}/3"), ""),
            State::Error(_) => ("更新失败".into(), "重试"),
            State::Verified(_) => ("正在安装…".into(), ""),
        };
        let right = if label.is_empty() { l + 452 } else { l + 336 };
        c.text(right - c.width(&status, 0), y + 227, &status, 0, INK);
        if !label.is_empty() {
            c.rect(l + 352, y + 210, 102, 34, 8, GREEN);
            c.text(l + 403 - c.width(label, 0) / 2, y + 227, label, 0, WHITE);
            self.hits.push(Hit(l + 352, y + 210, 102, 34, Act::Update));
        }
        match &self.settings.state {
            State::Error(s) => centered(&s.chars().take(34).collect::<String>(), 406, 1, 0xff5050),
            State::Downloading(..) | State::Retrying(_) => {
                centered("下载完成后将自动重启，关闭设置可取消下载", 406, 1, GRAY)
            }
            State::Available(_) => centered("更新将保存草稿并自动重启轻笺", 406, 1, GRAY),
            _ => {}
        }
    }
}
