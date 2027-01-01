# 轻笺 · Slip

轻笺是一款 Windows 本地卡片笔记应用。打开就能写，按 Enter 保存，关窗即退出。笔记和图片保存在本机 SQLite 数据库中，无需账号、网络或后台服务。

[下载 Windows x64 版](https://github.com/Layoomiety-why/Slip/releases/latest) · [查看发布记录](https://github.com/Layoomiety-why/Slip/releases) · [反馈问题](https://github.com/Layoomiety-why/Slip/issues)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/dark.png">
  <img src="docs/light.png" alt="轻笺主界面。左侧是记录热力图和多级标签，右侧是输入框与笔记卡片。">
</picture>

[白天模式](docs/light.png) · [夜晚模式](docs/dark.png)　截图中的笔记均为演示数据。

另有[实验性 macOS 移植版](开发/macOS/README.md)，目前需在 Mac 上自行构建。下文介绍 Windows 版。

## 开始使用

1. 在 [Releases](https://github.com/Layoomiety-why/Slip/releases/latest) 下载 `Slip-windows-x64.exe`，放到固定目录，双击运行。已在 Windows 11 x64 上测试。
2. 在顶部输入框写下第一条笔记，例如 `#生活/散步 河堤边新开了一家旧书店。`，按 Enter 保存。
3. 点击左侧的「生活」可查看它和所有子标签下的笔记。双击正文即可原位编辑。
4. 点击侧栏右下角的滑动开关切换外观。灰色太阳表示当前是白天模式，月亮表示夜晚模式。轻笺会记住选择。

## 版本与更新

从 v0.4.0 起，点击侧栏左下角的齿轮，打开「设置 → 关于」。点「检查更新」查看 GitHub 上的最新正式版。发现新版后，点「立即更新」即可下载并重启。下载中关闭设置可取消更新。

日常记笔记无需联网。更新仅请求公开的版本信息、程序和签名，不上传笔记。更新需要程序所在文件夹可写。轻笺会校验签名、保存草稿并在程序旁保留旧版备份。若新版未能正常启动，轻笺会尝试恢复旧版。早期版本请先从发布页下载一次新版，关闭程序后替换原位置的 EXE，保留原文件名和数据目录配置。

## 记录与回看

- **记录**　输入 `#` 补全标签，用 `/` 分层。支持 Markdown 加粗、列表、引用和行内代码。可直接粘贴剪贴板图片。首行只有标签时，阅读视图会在时间旁显示能整行放下的标签。编辑和导出保留原位置。
- **查找**　搜索多个关键词，或结合标签和日期，例如 `#生活/散步 旧书店`。悬停热力格可看日期与条数，点击可看当天记录。点击右下角箭头收起热力图。
- **随机漫步**　从所有未删除的笔记中抽取最多 5 条，包含今天。「换一批」排除当前批次，剩余不足 5 条时只展示剩余笔记。
- **整理**　点击卡片右上角的「···」复制纯文本或 Markdown、置顶、多选或删除。多选后可批量添加标签、导出或删除。添加多个标签时用空格分隔，自动跳过已有标签。误删后可从回收站恢复。

| 快捷键 | 操作 |
| --- | --- |
| Enter 或 Ctrl + Enter | 保存笔记 |
| Shift + Enter | 换行 |
| Ctrl + N | 新建笔记 |
| Ctrl + K | 聚焦搜索 |
| Ctrl + \ | 隐藏或展开侧栏 |
| Ctrl + B / Ctrl + I | 加粗 / 斜体 |
| Ctrl + Shift + 7 / 8 / 9 | 有序列表 / 无序列表 / 引用 |
| Esc | 关闭标签建议、退出搜索或取消编辑 |

## 数据、备份与升级

点击左上角「···」可查看实际数据目录、备份、恢复或导出全部 Markdown。含图片的导出结果请与同级图片目录一起保存。

默认数据目录为 `%LOCALAPPDATA%\Slip`。如需指定目录，先创建该目录，再在程序旁创建同名的 `.data-dir` 文件。例如 `Slip-windows-x64.exe` 对应 `Slip-windows-x64.data-dir`，文件用 UTF-8 写入一行绝对路径。环境变量 `SLIP_DATA_DIR` 的优先级更高。

- `slip.sqlite3` 保存笔记、图片、标签、草稿和回收站。首次使用新目录会打开空库。
- `theme.txt` 保存本机外观偏好。切换主题不会改写笔记。
- 升级前建议先备份并关闭轻笺，再用新版替换原程序，保留原文件名和目录配置。若升级后发现列表为空，先核对数据目录。

## 开发与测试

使用 Rust、Win32、RichEdit、GDI 和 SQLite。默认构建目标为 `slip-win32`。需要 Rust stable、Windows GNU 工具链和 GNU windres。详见[开发说明](开发/README.md)。

```powershell
Set-Location 开发
cargo test --release --locked
cargo build --release --locked
python -m pip install Pillow pywin32
python tests/check_ui.py target/release/slip-win32.exe
```

[Python 界面检查](开发/tests/check_ui.py) 在临时目录创建模拟笔记库，逐字输入英文、中文和混排样本，比较新建、阅读和编辑的字形像素宽高，并检查主题切换和重启恢复。需要可交互的 Windows 桌面。指定 `--screenshots ../docs` 可重新生成两张示例图。
