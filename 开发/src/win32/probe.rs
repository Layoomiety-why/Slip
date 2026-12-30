use super::*;
use std::{env, path::PathBuf};
pub struct Config {
    pub dir: PathBuf,
    pub measure: bool,
}
pub fn run_config() -> anyhow::Result<Config> {
    let measure = env::args_os().any(|a| a == "--measure");
    let dir = if measure {
        let cwd = env::current_dir()?.canonicalize()?;
        anyhow::ensure!(
            cwd.parent() == Some(env::temp_dir().canonicalize()?.as_path())
                && cwd
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .starts_with("slip-bench-")
                && cwd.join("fixture").is_file(),
            "需要独立测试目录"
        );
        cwd.join("data")
    } else if let Some(dir) = env::var_os("SLIP_DATA_DIR") {
        PathBuf::from(dir)
    } else {
        let path = env::current_exe()?.with_extension("data-dir");
        if path.exists() {
            let dir = PathBuf::from(std::fs::read_to_string(path)?.trim());
            anyhow::ensure!(dir.is_absolute() && dir.is_dir(), "轻笺数据目录不可用");
            dir
        } else {
            PathBuf::from(env::var("LOCALAPPDATA")?).join("Slip")
        }
    };
    Ok(Config { dir, measure })
}
pub unsafe fn probe(w: HWND, editor: HWND, start: Instant) {
    let ready = start.elapsed().as_micros();
    let focus = GetFocus() == editor;
    SendMessageW(editor, WM_CHAR, '测' as usize, 1);
    UpdateWindow(w);
    UpdateWindow(editor);
    GdiFlush();
    let hr = windows_sys::Win32::Graphics::Dwm::DwmFlush();
    let matched = read(editor) == "测";
    let input = start.elapsed().as_micros();
    let mut rc = std::mem::zeroed();
    GetClientRect(w, &mut rc);
    let _ = std::fs::write(
        "ready",
        format!(
            "{ready} {input} {focus} {matched} {hr} {} {} {}",
            GetDpiForWindow(w),
            rc.right,
            rc.bottom
        ),
    );
    set(editor, "");
    KillTimer(w, 81);
    SetTimer(w, 82, 4600, None);
    if env::args_os().any(|s| s == "--exercise") {
        SetTimer(w, 83, 160, None);
    }
}
