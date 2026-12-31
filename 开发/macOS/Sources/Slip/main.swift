import AppKit
import SlipCore

final class AppDelegate: NSObject, NSApplicationDelegate, NSWindowDelegate {
    var mainWindow: NSWindow?
    var workspace: Workspace?

    func applicationDidFinishLaunching(_ notification: Notification) {
        do {
            let store = try SQLiteStore(SQLiteStore.location())
            let window = NSWindow(
                contentRect: NSRect(x: 0, y: 0, width: 1080, height: 742),
                styleMask: [.titled, .closable, .miniaturizable, .resizable], backing: .buffered, defer: false)
            window.title = "轻笺 · Slip"
            window.isReleasedWhenClosed = false
            window.minSize = NSSize(width: 770, height: 580)
            window.titlebarAppearsTransparent = true
            window.titleVisibility = .hidden
            window.backgroundColor = .canvas
            window.center()
            window.setFrameAutosaveName("SlipMain")
            let root = try Workspace(store, frame: window.contentView!.bounds)
            workspace = root
            mainWindow = window
            window.delegate = self
            window.contentView = root
            menu()
            window.makeKeyAndOrderFront(nil)
            NSApp.activate(ignoringOtherApps: true)
            root.start()
            measureIfRequested(root, window: window)
        } catch {
            report(error)
            NSApp.terminate(nil)
        }
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { true }
    func windowShouldClose(_ sender: NSWindow) -> Bool { workspace?.mayClose() ?? true }
    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        workspace?.mayClose() == false ? .terminateCancel : .terminateNow
    }

    func menu() {
        let bar = NSMenu()
        func group(_ title: String) -> NSMenu {
            let item = NSMenuItem()
            let menu = NSMenu(title: title)
            item.submenu = menu
            bar.addItem(item)
            return menu
        }
        let app = group("轻笺")
        let about = Choice("关于轻笺") { [weak self] in self?.workspace?.about() }
        about.keyEquivalent = ","
        app.addItem(about)
        app.addItem(.separator())
        app.addItem(withTitle: "隐藏轻笺", action: #selector(NSApplication.hide(_:)), keyEquivalent: "h")
        app.addItem(withTitle: "退出轻笺", action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")
        let file = group("文件")
        for (title, key, action) in [
            ("新建笔记", "n", Workspace.newNote), ("搜索", "k", Workspace.find), ("切换侧栏", "\\", Workspace.toggleSidebar),
        ] {
            let item = Choice(title) { [weak self] in if let root = self?.workspace { action(root)() } }
            item.keyEquivalent = key
            file.addItem(item)
        }
        file.addItem(withTitle: "关闭窗口", action: #selector(NSWindow.performClose(_:)), keyEquivalent: "w")
        let edit = group("编辑")
        for (title, key, selector) in [
            ("撤销", "z", "undo:"), ("重做", "Z", "redo:"), ("剪切", "x", "cut:"), ("复制", "c", "copy:"),
            ("粘贴", "v", "paste:"), ("全选", "a", "selectAll:"),
        ] {
            edit.addItem(withTitle: title, action: NSSelectorFromString(selector), keyEquivalent: key)
        }
        let window = group("窗口")
        window.addItem(withTitle: "最小化", action: #selector(NSWindow.performMiniaturize(_:)), keyEquivalent: "m")
        NSApp.windowsMenu = window
        NSApp.mainMenu = bar
    }
}

let application = NSApplication.shared
let delegate = AppDelegate()
application.setActivationPolicy(.regular)
application.delegate = delegate
application.run()
