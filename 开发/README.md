# 轻笺 Windows 开发版

在此目录运行 cargo test --release --locked 和 cargo build --release --locked。使用 Rust stable Windows GNU 工具链及 GCC。为避开本机旧 MinGW 链接器冲突和中文目录兼容问题，本机使用以下 PowerShell 构建环境。请先将 Rust 工具链 bin 目录放入当前进程 PATH。

```powershell
$env:CARGO_TARGET_DIR = "$env:LOCALAPPDATA\SlipBuild\target"
$env:CARGO_HOME = "$env:LOCALAPPDATA\SlipBuild\cargo"
$env:RUSTFLAGS = '-C link-self-contained=yes'
$env:CC = 'D:\mingw64\bin\gcc.exe'
cargo test --release --locked
cargo build --release --locked
```

生成的 slip.exe 可单独运行。默认使用 %LOCALAPPDATA%\Slip，测试前请把 SLIP_DATA_DIR 设置为独立目录。启用 SLIP_BENCH 时会把首帧逻辑计时写入该目录的 frame-ms.txt。

备份和导出位于左上角更多菜单。请将备份存到笔记目录以外的位置。Markdown 导出包含同级 images 目录，移动笔记时一并保留。手动备份涵盖回收站、草稿和原图。
