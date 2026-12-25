import AppKit

final class AppDelegate: NSObject, NSApplicationDelegate, NSWindowDelegate {
    var window: NSWindow!
    var viewer: ViewerView!
    var pendingURL: URL?

    func applicationDidFinishLaunching(_ notification: Notification) {
        NSApp.setActivationPolicy(.regular)
        let screen = NSScreen.main?.visibleFrame ?? NSRect(x: 0, y: 0, width: 1440, height: 900)
        let width = min(1260, screen.width * 0.93)
        let height = min(840, screen.height * 0.92)
        let rect = NSRect(x: screen.midX - width / 2, y: screen.midY - height / 2, width: width, height: height)
        window = NSWindow(contentRect: rect, styleMask: [.titled, .closable, .miniaturizable, .resizable, .fullSizeContentView], backing: .buffered, defer: false)
        window.title = "OpenPhotos"
        window.titlebarAppearsTransparent = true
        window.titleVisibility = .hidden
        window.backgroundColor = Palette.bg
        window.minSize = NSSize(width: 550, height: 385)
        window.isMovableByWindowBackground = false
        window.standardWindowButton(.closeButton)?.isHidden = true
        window.standardWindowButton(.miniaturizeButton)?.isHidden = true
        window.standardWindowButton(.zoomButton)?.isHidden = true
        viewer = ViewerView(frame: NSRect(origin: .zero, size: rect.size))
        viewer.autoresizingMask = [.width, .height]
        viewer.onOpenFile = { [weak self] in self?.pick(folder: false) }
        viewer.onOpenFolder = { [weak self] in self?.pick(folder: true) }
        window.contentView = viewer
        window.delegate = self
        window.makeKeyAndOrderFront(nil)
        window.makeFirstResponder(viewer)
        NSApp.activate(ignoringOtherApps: true)
        installMenu()

        let args = CommandLine.arguments.dropFirst().filter { !$0.hasPrefix("-") }
        if let path = args.first {
            viewer.open(url: URL(fileURLWithPath: path))
        } else if let pendingURL {
            viewer.open(url: pendingURL)
            self.pendingURL = nil
        }
    }

    func application(_ application: NSApplication, open urls: [URL]) {
        guard let url = urls.first else { return }
        if viewer != nil {
            viewer.open(url: url)
        } else {
            pendingURL = url
        }
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { true }

    func windowShouldClose(_ sender: NSWindow) -> Bool {
        guard let viewer else { return true }
        if viewer.allowClose { return true }
        viewer.requestLeave { [weak self] in
            self?.viewer.allowClose = true
            self?.window.close()
            self?.viewer.allowClose = false
        }
        return false
    }

    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        guard let viewer, viewer.hasUnsavedEdit() || viewer.exporting || viewer.saving else { return .terminateNow }
        viewer.requestLeave({
            NSApp.reply(toApplicationShouldTerminate: true)
        }, stay: {
            NSApp.reply(toApplicationShouldTerminate: false)
        })
        return .terminateLater
    }

    private func pick(folder: Bool) {
        let panel = NSOpenPanel()
        panel.canChooseFiles = !folder
        panel.canChooseDirectories = folder
        panel.allowsMultipleSelection = false
        panel.beginSheetModal(for: window) { [weak self] response in
            guard response == .OK, let url = panel.url else { return }
            self?.viewer.open(url: url)
        }
    }

    private func installMenu() {
        let menu = NSMenu()
        let appItem = NSMenuItem()
        let appMenu = NSMenu()
        appMenu.addItem(withTitle: "Quit OpenPhotos", action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")
        appItem.submenu = appMenu
        menu.addItem(appItem)
        let fileItem = NSMenuItem()
        let file = NSMenu(title: "File")
        file.addItem(withTitle: "Open…", action: #selector(openFile), keyEquivalent: "o")
        let folder = file.addItem(withTitle: "Open Folder…", action: #selector(openFolder), keyEquivalent: "o")
        folder.keyEquivalentModifierMask = [.command, .shift]
        file.addItem(withTitle: "Close", action: #selector(NSWindow.performClose(_:)), keyEquivalent: "w")
        fileItem.submenu = file
        menu.addItem(fileItem)
        NSApp.mainMenu = menu
    }

    @objc private func openFile() { pick(folder: false) }
    @objc private func openFolder() { pick(folder: true) }
}
