import AppKit

// Invoked only by Scripts/measure.py in its marked, temporary sample library.
@MainActor
func measureIfRequested(_ workspace: Workspace, window: NSWindow) {
    let folder = workspace.store.directory.resolvingSymlinksInPath().standardizedFileURL
    let temp = FileManager.default.temporaryDirectory.resolvingSymlinksInPath().standardizedFileURL
    guard CommandLine.arguments.contains("--measure"),
        folder.path.hasPrefix(temp.path + "/slip-sample-"),
        ProcessInfo.processInfo.environment["SLIP_DATA_DIR"] != nil,
        (try? String(contentsOf: folder.appendingPathComponent(".measure"), encoding: .utf8)) == "Slip test only",
        workspace.composer.text.isEmpty
    else { return }

    let field = workspace.composer.input
    guard window.firstResponder === field else { fatalError("未获得焦点") }
    field.insertText("测", replacementRange: field.selectedRange())
    window.displayIfNeeded()
    guard field.string == "测", workspace.notes.count == Workspace.firstPage else { fatalError("输入或分页失败") }
    print("SLIP_READY")
    fflush(stdout)
    workspace.composer.load("")
    DispatchQueue.main.asyncAfter(deadline: .now() + 2) { window.performClose(nil) }
}
