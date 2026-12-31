use super::*;
use anyhow::{ensure, Context, Result};
use semver::Version;
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::Command,
    sync::mpsc::{self, Receiver, Sender},
    time::Duration,
};
mod download;
use download::Transfer;

const API: &str = "https://api.github.com/repos/Layoomiety-why/Slip/releases/latest";
pub const REPO: &str = "https://github.com/Layoomiety-why/Slip";
const ASSET: &str = "Slip-windows-x64.exe";
const CURRENT: &str = env!("CARGO_PKG_VERSION");
const LIMIT: u64 = 100 * 1024 * 1024;

#[derive(Clone)]
pub struct Release {
    pub tag: String,
    size: u64,
}
fn newer(tag: &str, current: &str) -> Result<bool> {
    let v = Version::parse(tag.strip_prefix('v').context("版本格式错误")?)?;
    ensure!(v.pre.is_empty() && v.build.is_empty(), "版本格式错误");
    Ok(v > Version::parse(current)?)
}
fn parse(data: &[u8], current: &str) -> Result<Option<Release>> {
    let json: serde_json::Value = serde_json::from_slice(data)?;
    ensure!(
        json["draft"] == false && json["prerelease"] == false,
        "没有正式版本"
    );
    let tag = json["tag_name"].as_str().context("缺少版本号")?;
    if !newer(tag, current)? {
        return Ok(None);
    }
    let assets = json["assets"].as_array().context("缺少安装文件")?;
    let size_of = |name: &str| {
        assets
            .iter()
            .find(|a| a["name"] == name)
            .and_then(|a| a["size"].as_u64())
            .unwrap_or(0)
    };
    let size = size_of(ASSET);
    ensure!(
        (1..=LIMIT).contains(&size) && size_of(&format!("{ASSET}.sig")) == 64,
        "发布文件或签名不完整"
    );
    Ok(Some(Release {
        tag: tag.into(),
        size,
    }))
}
fn verify(tag: &str, data: &[u8], sig: &[u8]) -> Result<()> {
    let key = ed25519_dalek::VerifyingKey::from_bytes(include_bytes!("../../assets/update.pub"))?;
    let mut msg = format!("Slip-windows-x64\0{tag}\0").into_bytes();
    msg.extend_from_slice(data);
    key.verify_strict(&msg, &ed25519_dalek::Signature::from_slice(sig)?)
        .context("签名验证失败，已停止更新")
}
pub enum State {
    Idle,
    Checking,
    Latest,
    Available(Release),
    Downloading(u64, u64),
    Retrying(u32),
    Error(String),
    Verified(Vec<u8>),
}
#[derive(Default)]
pub struct Settings {
    pub open: bool,
    pub state: State,
    rx: Option<Receiver<State>>,
    last_progress: Option<Instant>,
    pub restart: Option<Replacement>,
}
impl Default for State {
    fn default() -> Self {
        Self::Idle
    }
}
fn work(r: Option<Release>, tx: &Sender<State>) -> Result<State> {
    let transfer = Transfer::new(tx);
    if let Some(r) = r {
        let url = format!("{REPO}/releases/download/{}/{ASSET}", r.tag);
        let sig = transfer.fetch(&format!("{url}.sig"), Some(64))?;
        tx.send(State::Downloading(0, 0))?;
        let data = transfer.fetch(&url, Some(r.size))?;
        verify(&r.tag, &data, &sig)?;
        Ok(State::Verified(data))
    } else {
        Ok(transfer
            .latest(CURRENT)?
            .map_or(State::Latest, State::Available))
    }
}
impl Settings {
    pub unsafe fn start(&mut self, w: HWND) {
        if self.rx.is_some() {
            return;
        }
        let release = if let State::Available(r) = &self.state {
            Some(r.clone())
        } else {
            None
        };
        self.state = if release.is_some() {
            State::Downloading(0, 0)
        } else {
            State::Checking
        };
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let result = work(release, &tx).unwrap_or_else(|e| State::Error(e.to_string()));
            let _ = tx.send(result);
        });
        SetTimer(w, 87, 100, None);
    }
    pub unsafe fn close(&mut self, w: HWND) {
        self.open = false;
        if self.rx.take().is_some() {
            self.state = State::Idle;
        }
        KillTimer(w, 87);
    }
}
impl App {
    pub unsafe fn poll_update(&mut self) {
        let Some(rx) = &self.settings.rx else { return };
        let Some(state) = rx.try_iter().last() else {
            if let State::Downloading(_, speed) = &mut self.settings.state {
                if *speed > 0
                    && self
                        .settings
                        .last_progress
                        .is_some_and(|t| t.elapsed() >= Duration::from_secs(2))
                {
                    *speed = 0;
                    redraw(self.win);
                }
            }
            return;
        };
        self.settings.last_progress = Some(Instant::now());
        if !matches!(
            state,
            State::Downloading(..) | State::Retrying(_) | State::Checking
        ) {
            self.settings.rx = None;
            KillTimer(self.win, 87);
        }
        self.settings.state = if let State::Verified(data) = state {
            if !self.remember() {
                State::Error("草稿保存失败，已停止更新".into())
            } else {
                match std::env::current_exe()
                    .context("无法定位程序")
                    .and_then(|exe| replace(&exe, &data))
                {
                    Ok(r) => {
                        self.settings.restart = Some(r);
                        DestroyWindow(self.win);
                        return;
                    }
                    Err(e) => State::Error(e.to_string()),
                }
            }
        } else {
            state
        };
        redraw(self.win);
    }
}

// Windows permits renaming a running image. Keep it alive as the rollback
// supervisor until the new process has opened its library and painted.
pub struct Replacement {
    exe: PathBuf,
    backup: PathBuf,
}
fn move_new(from: &Path, to: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    let path = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
    if unsafe {
        windows_sys::Win32::Storage::FileSystem::MoveFileW(path(from).as_ptr(), path(to).as_ptr())
    } == 0
    {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}
fn replace(exe: &Path, data: &[u8]) -> Result<Replacement> {
    let id = std::process::id();
    let tmp = exe.with_extension(format!("{id}.part"));
    let backup = exe.with_extension(format!("exe.{CURRENT}.{id}.bak"));
    let mut f = fs::File::create_new(&tmp).context("无法写入程序目录，请检查权限")?;
    let result = (|| {
        f.write_all(data)?;
        f.sync_all()?;
        drop(f);
        ensure!(fs::read(&tmp)? == data, "写入校验失败");
        move_new(exe, &backup).context("无法备份旧版本")?;
        if let Err(e) = move_new(&tmp, exe) {
            move_new(&backup, exe).context("恢复失败，请检查程序目录中的备份")?;
            return Err(e).context("更新失败，已恢复旧版本");
        }
        Ok(Replacement {
            exe: exe.into(),
            backup,
        })
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}
impl Replacement {
    fn restore(&self) -> Result<()> {
        let failed = self
            .exe
            .with_extension(format!("{}.failed", std::process::id()));
        move_new(&self.exe, &failed)?;
        move_new(&self.backup, &self.exe)?;
        let _ = fs::remove_file(failed);
        Ok(())
    }
    pub fn restart(self) -> Result<()> {
        use std::process::Stdio;
        let mut child = Command::new(&self.exe)
            .arg("--update-start")
            .stdout(Stdio::piped())
            .spawn();
        if let Ok(p) = &mut child {
            let mut pipe = p.stdout.take().unwrap();
            let (tx, rx) = mpsc::channel();
            std::thread::spawn(move || {
                let mut b = [0; 2];
                if pipe.read_exact(&mut b).is_ok() && &b == b"OK" {
                    let _ = tx.send(());
                }
            });
            if rx.recv_timeout(Duration::from_secs(45)).is_ok() {
                return Ok(());
            }
            if p.try_wait()?.is_none() {
                p.kill()?;
                p.wait()?;
            }
        }
        self.restore().context("恢复失败，请检查程序目录中的备份")?;
        Command::new(&self.exe).spawn()?;
        anyhow::bail!("新版启动失败，已恢复原版本")
    }
}
pub fn ready() {
    if std::env::args_os()
        .nth(1)
        .is_some_and(|a| a == "--update-start")
    {
        let mut out = std::io::stdout().lock();
        let _ = out.write_all(b"OK");
        let _ = out.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_upgrade_only() -> Result<()> {
        let release = |tag: &str| {
            serde_json::to_vec(&serde_json::json!({
                "tag_name":tag, "draft":false, "prerelease":false,
                "assets":[{"name":ASSET,"size":123},{"name":"Slip-windows-x64.exe.sig","size":64}]
            }))
            .unwrap()
        };
        assert!(parse(&release("v0.3.2"), "0.4.0")?.is_none());
        assert!(parse(&release("v0.4.0"), "0.4.0")?.is_none());
        assert!(parse(&release("v0.10.0"), "0.4.0")?.is_some());
        assert!(parse(&release("v1.0.0-beta"), "0.4.0").is_err());
        assert!(parse(&release("v0.5.0/../"), "0.4.0").is_err());
        assert!(verify("v1.0.0", b"corrupt", &[0; 64]).is_err());
        Ok(())
    }
    #[test]
    fn backup_and_rollback() -> Result<()> {
        let dir = std::env::temp_dir().join(format!("slip-update-test-{}", std::process::id()));
        fs::create_dir(&dir)?;
        let exe = dir.join("轻笺.exe");
        fs::write(&exe, b"old")?;
        let update = replace(&exe, b"new")?;
        assert_eq!(fs::read(&exe)?, b"new");
        assert_eq!(fs::read(&update.backup)?, b"old");
        assert!(replace(&exe, b"other").is_err());
        update.restore()?;
        assert_eq!(fs::read(&exe)?, b"old");
        fs::remove_file(exe)?;
        fs::remove_dir(dir)?;
        Ok(())
    }
}
