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

默认生成 slip-win32.exe。安装版位于 F:\Program Files\Slip\轻笺.exe，旁边的轻笺.data-dir 指向 F:\AppData\Slip。日常使用请从开始菜单的「轻笺 Slip」启动。下面的开发入口不共享 F 盘库。本机可直接运行「运行/轻笺-Win32.exe」。旧版保留为可选构建 cargo build --release --locked --features legacy --bin slip。两个版本共用 %LOCALAPPDATA%\Slip\slip.sqlite3 和 slip.lock，同一个库同时只能打开一个窗口。可在启动前用 SLIP_DATA_DIR 指定其他目录。

左上角「···」提供手动备份、恢复、导出全部 Markdown 和查看数据目录。建议把备份存到笔记目录以外的位置。备份包括回收站、草稿和原图。恢复前程序会先备份当前库。导出的笔记.md 和同级 images 目录应一起移动。

## Win32 性能复测

在开发目录运行 python src/win32/measure.py "运行/轻笺-Win32.exe"。脚本使用 psutil 和 Pillow，创建独立临时目录，覆盖 src/win32/installed-results.json。每轮重新启动进程和创建模拟库。首轮空库包含建表。其他各轮的首条笔记含一张 800×480 PNG。脚本检查退出状态及落盘内容。只有带 --measure 参数且临时目录带测试标记才会执行输入探针。

- launch_ms 从调用 Popen 前到收到首字回读标记，含创建进程和轮询。main_us 前两项为进入 Rust main 至聚焦、至回读的微秒数，后续为焦点检查、字符检查、DwmFlush 返回值、DPI、客户区宽高。
- samples 各列为启动后秒数、子进程数、USS、工作集、私有提交、系统报告的峰值工作集。内存单位均为 MiB。每约 100 ms 采样。median 对空闲场景取标记后 1.2 秒起至关窗，操作场景取标记后 0.3 至 3.55 秒，各自计算前三项内存中位数。peak_uss 为该时段采样最大值。
- 默认单元测试使用隐藏原生控件和离屏画布。设置 SLIP_BUTTON_RENDER 为可写 PNG 路径，可保存 200% 缩放下的按钮局部测试图。

## 使用与安装

- 再次启动轻笺可唤醒同一笔记库的窗口。Tools 3000 的「启动程序」选择轻笺.exe，参数填 `--toggle`，在前台再次触发时最小化。留空则始终唤醒。两种方式都能从完全退出状态启动。

- 点击侧栏右上角三横线或按 Ctrl+\ 隐藏侧栏，收起后点击左上角三横线恢复。

- 随机漫步从所有未删除的笔记中随机选取最多 5 条，包括今天的笔记。「换一批」排除当前批次，剩余不足 5 条时只展示剩余笔记。全部笔记已在当前批次时显示「已显示全部笔记」。
- 点击卡片右上角「···」打开菜单，可用上下键和 Enter 选择，Esc 或点击外部关闭。删除的笔记可从回收站恢复。

- 新建和编辑时 Enter 或 Ctrl+Enter 保存，Shift+Enter 换行。Ctrl+N 新建，Ctrl+K 搜索。输入法组合期间优先交给输入法。
- Ctrl+B 加粗、Ctrl+I 斜体、Ctrl+Shift+X 删除线，Ctrl+1/2/3 设置标题，Ctrl+0 清除行前格式，Ctrl+Shift+7/8/9 为有序列表、无序列表、引用。RichEdit 支持 Ctrl+Z 撤销和 Ctrl+Y 重做。标签在输入时显示为蓝色，保存为纯文本。
- 输入 # 后用方向键、鼠标或滚轮选标签，Tab 或 Enter 确认，Esc 关闭。输入新标签后空格结束。输入井号和空格表示标题。
- 搜索空格分开的多个词，#标签可精确限定标签，父标签包含子级。在搜索结果页的「筛选」菜单选自定义日期后直接编辑搜索框中的 YYYY-MM-DD..YYYY-MM-DD。取消搜索用 Esc 或 ×。
- 构建图标资源使用 GNU windres，图标源在 assets/icons.ps1。install-local.py 仅供本机首次安装，依赖 pywin32 和已关闭的旧版轻笺库，遇到已有目标会停止。升级只更换程序并保留数据目录配置。

## 发布更新

同步 main 只会更新源码。每次发版还需单独创建 GitHub Release，标签使用 v 加三段版本号。先核对 Cargo.toml、Cargo.lock、assets/app.rc 与编译结果的版本。用通过测试的发布构建执行以下签名命令，示例版本为 v0.4.0。

```powershell
python sign_release.py v0.4.0 "$env:CARGO_TARGET_DIR\release\slip-win32.exe" "$env:CARGO_TARGET_DIR\release\Slip-windows-x64.exe.sig"
```

签名脚本需要 pywin32 和 cryptography。私钥由发布者的 Windows 用户通过 DPAPI 保护，保存在仓库外的 %LOCALAPPDATA%\SlipBuild\release-key.dpapi。保留该用户的密钥和恢复条件，勿重新初始化。应用使用 assets/update.pub 验证 Ed25519 签名，签名内容依次为 ASCII 的 Slip-windows-x64、零字节、版本标签、零字节和 EXE 原文。

在草稿 Release 中上传 Slip-windows-x64.exe 和 Slip-windows-x64.exe.sig。核对提交、文件名、大小和 SHA-256 后发布为最新正式版。再次检查 latest 接口和两个附件，确认应用可验证下载内容。

更新请求使用 WinHTTP 自动跟随 Windows 系统代理。网络短暂中断时最多自动重试三次，支持同一次下载内续传。关闭设置会取消下载。GitHub API 限流时使用官方最新发布页检查版本。运行 python tests/check_scroll.py 路径时须在独立 Win32 桌面使用模拟笔记库。执行 cargo test --release --locked live_signed_download -- --ignored --nocapture 可单独验证 GitHub 正式附件中断续传和验签，不执行安装。
