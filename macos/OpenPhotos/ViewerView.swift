import AppKit
import AVFoundation

enum Mode { case home, grid, view }

final class ViewerView: NSView {
    override var isFlipped: Bool { true }
    override var acceptsFirstResponder: Bool { true }

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        registerForDraggedTypes([.fileURL])
        observePressure()
        DispatchQueue.global(qos: .utility).async { [weak self] in
            let loaded = PrivateStore.loadFavorites()
            DispatchQueue.main.async {
                self?.favorites = loaded
                self?.needsDisplay = true
            }
        }
    }

    private func observePressure() {
        NotificationCenter.default.addObserver(forName: ProcessInfo.thermalStateDidChangeNotification, object: nil, queue: .main) { [weak self] _ in
            self?.releaseSpareImages()
        }
        NotificationCenter.default.addObserver(forName: .NSProcessInfoPowerStateDidChange, object: nil, queue: .main) { [weak self] _ in
            self?.releaseSpareImages()
        }
    }

    func releaseSpareImages() {
        let keep = current?.url
        thumbs = thumbs.filter { $0.key == keep }
        if ProcessInfo.processInfo.thermalState == .serious || ProcessInfo.processInfo.isLowPowerModeEnabled {
            homeBraies = nil
            homeMonument = nil
        }
        needsDisplay = true
    }

    override func draggingEntered(_ sender: NSDraggingInfo) -> NSDragOperation { .copy }

    override func performDragOperation(_ sender: NSDraggingInfo) -> Bool {
        guard let url = sender.draggingPasteboard.readObjects(forClasses: [NSURL.self], options: nil)?.first as? URL else { return false }
        guard allowNavigation() else { return false }
        open(url: url)
        return true
    }

    var mode: Mode = .home
    var items: [MediaItem] = []
    var index = 0
    var view = OpView(zoom: 0, has_zoom: 0, pan_x: 0, pan_y: 0, turns: 0)
    var image: CGImage?
    var imageSize = CGSize.zero
    var error: String?
    var strip = true
    var info = false
    var favorites = Set<String>()
    var hover: CGPoint?
    var player: AVPlayer?
    var playerLayer: AVPlayerLayer?
    var playing = false
    var thumbs: [URL: CGImage] = [:]
    var onOpenFile: (() -> Void)?
    var onOpenFolder: (() -> Void)?
    var onNeedsRedraw: (() -> Void)?
    var editing = false
    var cropping = false
    var trimming = false
    var tool: DrawTool = .pen
    var swatch = 2
    var inkWidth: CGFloat = 8
    var strokes: [Stroke] = []
    var redoStrokes: [Stroke] = []
    var activeStroke: Stroke?
    var crop = CGRect(x: 0.08, y: 0.08, width: 0.84, height: 0.84)
    var cropRatio: CGFloat?
    var cropSession = false
    var compareItem: MediaItem?
    var compareImage: CGImage?
    var trimStart = 0.0
    var trimEnd = 0.0
    var keepAudio = true
    var hasAudio = false
    var help = false
    var slideTimer: Timer?
    var benchWritten = false
    var toast: String?
    var speed: Float = 1
    var looping = false
    var speedMenu = false
    var exporting = false
    var trimFrames: [CGImage?] = []
    var editURL: URL?
    var editSession = UUID()
    var editTurns: UInt8 = 0
    var saving = false
    var pendingLeave: (() -> Void)?
    var pasteURL: URL?
    var allowClose = false
    var editRevision = 0
    var savingRevision = 0
    var pendingStay: (() -> Void)?
    var galleryScroll: CGFloat = 0
    var tile: UInt32 = 210
    var volume: Float = 0.75
    var popup: String?
    var catalogGeneration = 0
    var loadGeneration = 0
    let rates: [UInt16] = [50, 75, 100, 125, 150, 175, 200]
    var cropDrag: CropDrag?
    var trimDrag: TrimEdge?
    var homeLogo: NSImage?
    var homeBraies: NSImage?
    var homeMonument: NSImage?
    var thumbRequests = 0
    var thumbDecodes = 0
    var thumbHits = 0

    private var dragStart: CGPoint?
    private var dragMoved = false
    private var seeking = false
    private var timeObserver: Any?
    private var endObserver: NSObjectProtocol?

    var current: MediaItem? { items.indices.contains(index) ? items[index] : nil }

    func layoutState() -> OpLayout {
        let video = current?.video == true && error == nil
        return op_layout(OpLayoutInput(
            width: Float(bounds.width),
            height: Float(bounds.height),
            fullscreen: window?.styleMask.contains(.fullScreen) == true ? 1 : 0,
            view: mode == .view ? 1 : 0,
            editing: editing || trimming ? 1 : 0,
            controls: 1,
            video: video ? 1 : 0,
            error: error == nil ? 0 : 1,
            strip: strip ? 1 : 0,
            catalog_len: UInt32(items.count),
            trim: trimming ? 1 : 0,
            photo_edit: editing ? 1 : 0,
            cropping: cropping ? 1 : 0,
            info: info ? 1 : 0,
            compare: compareItem == nil ? 0 : 1,
            tile: tile
        ))
    }

    func dpi() -> Float { Float(window?.backingScaleFactor ?? 2) }

    func open(url: URL) {
        guard allowNavigation() else { return }
        let url = url.resolvingSymlinksInPath().standardizedFileURL
        catalogGeneration += 1
        let generation = catalogGeneration
        if url.hasDirectoryPath {
            items = []
            index = 0
            mode = .home
            DispatchQueue.global(qos: .userInitiated).async { [weak self] in
                Media.maybeDelayScan()
                let scanned = Media.scan(folder: url)
                DispatchQueue.main.async {
                    guard let self, self.catalogGeneration == generation else { return }
                    self.items = scanned
                    self.index = 0
                    self.mode = scanned.isEmpty ? .home : .view
                    self.showCurrent()
                }
            }
            return
        }
        let item = MediaItem(url: url, video: Media.kind(of: url) == .video)
        items = [item]
        index = 0
        mode = .view
        showCurrent()
        let folder = url.deletingLastPathComponent()
        DispatchQueue.global(qos: .utility).async { [weak self] in
            Media.maybeDelayScan()
            let scanned = Media.scan(folder: folder)
            DispatchQueue.main.async {
                guard let self, self.catalogGeneration == generation else { return }
                self.items = scanned
                if let found = scanned.firstIndex(where: { $0.url == url }) {
                    self.index = found
                } else if Media.kind(of: url) != nil {
                    self.items.insert(item, at: 0)
                    self.index = 0
                }
                self.needsDisplay = true
                self.requestVisibleThumbs()
            }
        }
    }

    func hasUnsavedEdit() -> Bool {
        if trimming { return true }
        guard editing else { return false }
        return !strokes.isEmpty || cropSession || view.turns != editTurns || activeStroke != nil
    }

    func allowNavigation() -> Bool {
        if exporting || saving {
            toast = "Finish or cancel the export first"
            needsDisplay = true
            return false
        }
        if hasUnsavedEdit() {
            requestLeave(nil)
            return false
        }
        if editing || trimming { cancelEdit() }
        return true
    }

    func noteEdit() {
        editRevision += 1
    }

    func requestLeave(_ proceed: (() -> Void)?, stay: (() -> Void)? = nil) {
        if exporting || saving {
            toast = "Finish or cancel the export first"
            needsDisplay = true
            stay?()
            return
        }
        guard hasUnsavedEdit() else {
            if editing || trimming { cancelEdit() }
            proceed?()
            return
        }
        let alert = NSAlert()
        alert.messageText = "Discard changes?"
        alert.informativeText = "Your edits will be lost. The original will stay intact."
        alert.addButton(withTitle: "Save a copy")
        alert.addButton(withTitle: "Discard")
        alert.addButton(withTitle: "Keep editing")
        let response = alert.runModal()
        if response == .alertFirstButtonReturn {
            pendingLeave = proceed
            pendingStay = stay
            saveEdit()
        } else if response == .alertSecondButtonReturn {
            cancelEdit()
            proceed?()
        } else {
            stay?()
        }
    }

    func showCurrent() {
        image = nil
        error = nil
        view = op_view_fit(view)
        view.turns = 0
        player?.pause()
        if let timeObserver, let player { player.removeTimeObserver(timeObserver) }
        timeObserver = nil
        if let endObserver { NotificationCenter.default.removeObserver(endObserver) }
        endObserver = nil
        playerLayer?.removeFromSuperlayer()
        player = nil
        playerLayer = nil
        playing = false
        speedMenu = false
        guard let item = current else { needsDisplay = true; return }
        loadGeneration += 1
        let generation = loadGeneration
        let scale = window?.backingScaleFactor ?? 2
        let url = item.url
        if item.video {
            imageSize = .zero
            startVideo(url)
            requestVisibleThumbs()
            needsDisplay = true
            return
        }
        let layout = layoutState()
        let area = layout.image
        let zoom = view.has_zoom == 0 ? nil : CGFloat(view.zoom)
        DispatchQueue.global(qos: .userInitiated).async { [weak self] in
            let loaded = Media.loadPhoto(url: url, areaWidth: CGFloat(area.w), areaHeight: CGFloat(area.h), scale: scale, zoom: zoom)
            DispatchQueue.main.async {
                guard let self, self.loadGeneration == generation, self.current?.url == url else { return }
                if let loaded {
                    self.image = loaded.image
                    self.imageSize = loaded.size
                } else {
                    self.error = "Check the file or try a different format."
                }
                self.needsDisplay = true
            }
        }
        requestVisibleThumbs()
        needsDisplay = true
    }

    private func startVideo(_ url: URL) {
        wantsLayer = true
        let player = AVPlayer(url: url)
        let layer = AVPlayerLayer(player: player)
        layer.videoGravity = .resizeAspect
        self.layer?.addSublayer(layer)
        self.player = player
        self.playerLayer = layer
        player.volume = volume
        player.defaultRate = speed
        player.play()
        player.rate = speed
        playing = true
        let asset = AVURLAsset(url: url)
        Task {
            guard let track = try? await asset.loadTracks(withMediaType: .video).first else { return }
            let natural = (try? await track.load(.naturalSize)) ?? .zero
            let transform = (try? await track.load(.preferredTransform)) ?? .identity
            let size = natural.applying(transform)
            await MainActor.run {
                guard self.current?.url == url else { return }
                self.imageSize = CGSize(width: abs(size.width), height: abs(size.height))
                self.placeVideo()
                self.needsDisplay = true
            }
        }
        timeObserver = player.addPeriodicTimeObserver(forInterval: CMTime(seconds: 0.2, preferredTimescale: 600), queue: .main) { [weak self] _ in
            guard let self else { return }
            if self.trimming, let player = self.player, player.currentTime().seconds >= self.trimEnd {
                player.pause()
                self.playing = false
            }
            let footer = CGRect(self.layoutState().footer)
            self.setNeedsDisplay(footer)
        }
        endObserver = NotificationCenter.default.addObserver(forName: .AVPlayerItemDidPlayToEndTime, object: player.currentItem, queue: .main) { [weak self] _ in
            guard let self else { return }
            if self.looping {
                self.player?.seek(to: .zero)
                self.player?.rate = self.speed
                self.playing = true
            } else {
                self.playing = false
            }
            self.needsDisplay = true
        }
        placeVideo()
    }

    private func placeVideo() {
        guard let layer = playerLayer else { return }
        let layout = layoutState()
        let dest = imageRect(layout)
        layer.frame = CGRect(x: CGFloat(dest.x), y: CGFloat(dest.y), width: CGFloat(dest.w), height: CGFloat(dest.h))
    }

    func requestVisibleThumbs() {
        let layout = layoutState()
        var wanted: [(URL, Int)] = []
        if mode == .grid {
            let cols = max(1, Int(layout.cols))
            let rowH = max(CGFloat(layout.row), 1)
            let firstRow = max(0, Int(floor(galleryScroll / rowH)) - 1)
            let lastRow = Int(ceil((galleryScroll + CGFloat(layout.grid_area.h)) / rowH)) + 1
            let start = max(0, firstRow * cols)
            let end = min(items.count, (lastRow + 1) * cols)
            if start < end {
                for item in items[start..<end] {
                    wanted.append((item.url, Int(CGFloat(layout.cell) * (window?.backingScaleFactor ?? 2))))
                }
            }
        } else if mode == .view, layout.strip.h > 0 {
            let pitch: CGFloat = 75
            let cap = max(1, Int((CGFloat(layout.strip.w) - 130) / pitch))
            let shown = min(items.count, cap)
            let start = min(max(0, index - shown / 2), max(0, items.count - shown))
            let end = min(items.count, start + shown)
            let pixels = Int(65 * (window?.backingScaleFactor ?? 2))
            if start < end {
                for item in items[start..<end] { wanted.append((item.url, pixels)) }
            }
        }
        for (url, pixels) in wanted {
            thumbRequests += 1
            if let cached = ThumbCache.shared.image(for: url, pixels: pixels) {
                thumbHits += 1
                thumbs[url] = cached
                continue
            }
            ThumbCache.shared.request(url: url, pixels: pixels, video: Media.kind(of: url) == .video) { [weak self] image in
                guard let self, let image else { return }
                self.thumbDecodes += 1
                self.thumbs[url] = image
                self.needsDisplay = true
            }
        }
    }

    func step(_ delta: Int) {
        guard allowNavigation(), items.count > 1 else { return }
        index = (index + delta + items.count) % items.count
        showCurrent()
    }

    func imageRect(_ layout: OpLayout) -> OpRect {
        guard imageSize.width > 0 else { return layout.image }
        return op_view_bounds(view, layout.image, UInt32(imageSize.width), UInt32(imageSize.height), dpi())
    }

    override func draw(_ dirtyRect: NSRect) {
        Palette.bg.setFill()
        bounds.fill()
        let layout = layoutState()
        switch mode {
        case .home: drawHome(layout)
        case .grid: drawGrid(layout)
        case .view: drawViewer(layout)
        }
        drawTop(layout)
        if help { drawHelp() }
        if speedMenu { drawSpeedMenu() }
        if let toast { drawText(toast, in: CGRect(x: bounds.midX - 160, y: bounds.height - 96, width: 320, height: 28), size: 13, weight: .medium, color: Palette.ink, align: .center) }
        placeVideo()
        noteBenchFrame()
    }

    private func drawHome(_ layout: OpLayout) {
        let w = CGFloat(layout.screen.w)
        let h = CGFloat(layout.screen.h)
        let area = CGRect(x: 0, y: 52, width: w, height: max(190, h - 52 - 82))
        let gradient = NSGradient(colors: [NSColor(srgbRed: 0x13/255, green: 0x18/255, blue: 0x1d/255, alpha: 1), Palette.bg])
        gradient?.draw(in: area, angle: 90)
        drawPrints(in: area)
        let x = min(max(w * 0.075, 34), 130)
        let heading: CGFloat = w < 980 ? 34 : 46
        let y = area.midY - 114
        drawText("Photos and videos", in: CGRect(x: x - 2, y: y, width: w - x * 2, height: heading + 16), size: heading, weight: .semibold, color: Palette.ink)
        drawText("Drop a file or folder here", in: CGRect(x: x, y: y + heading + 22, width: w - x * 2, height: 26), size: 16, weight: .regular, color: Palette.soft)
        let actions = y + heading + 22 + 58
        drawLabelButton(CGRect(x: x, y: actions, width: 154, height: 44), title: "Open file", icon: .photo, primary: true)
        drawLabelButton(CGRect(x: x + 165, y: actions, width: 157, height: 44), title: "Open folder", icon: .folder, primary: false)
        Icons.draw(.paste, at: CGPoint(x: x + 9, y: actions + 44 + 16 + 16), size: 17, color: Palette.soft)
        drawText("Paste from clipboard", in: CGRect(x: x + 26, y: actions + 60, width: 151, height: 32), size: 13, weight: .medium, color: Palette.soft)
        drawKeycap(CGRect(x: x + 177, y: actions + 65, width: 42, height: 22), "⌘V")
        let cy = area.maxY + 82 * 0.43
        Icons.draw(.heart, at: CGPoint(x: x + 10, y: cy), size: 18, color: Palette.muted)
        drawText("Favorites", in: CGRect(x: x + 28, y: cy - 14, width: 68, height: 28), size: 13.5, weight: .medium, color: Palette.muted)
        drawKeycap(CGRect(x: x + 102, y: cy - 11, width: 42, height: 22), "⌘L")
        if w > 610 {
            Icons.draw(.keyboard, at: CGPoint(x: w - x - 124, y: cy), size: 19, color: Palette.muted)
            drawText("Shortcuts", in: CGRect(x: w - x - 106, y: cy - 14, width: 80, height: 28), size: 13.5, weight: .medium, color: Palette.muted)
            drawKeycap(CGRect(x: w - x - 31, y: cy - 11, width: 31, height: 22), "F1")
        }
    }

    private func drawPrints(in area: CGRect) {
        if homeMonument == nil { homeMonument = NSImage(contentsOfFile: Bundle.main.path(forResource: "monument", ofType: "jpg") ?? "") }
        if homeBraies == nil { homeBraies = NSImage(contentsOfFile: Bundle.main.path(forResource: "braies", ofType: "jpg") ?? "") }
        guard let monument = homeMonument, let braies = homeBraies else { return }
        let margin = min(max(area.width * 0.075, 34), 130)
        let avail = area.width - max(margin + 350, area.width * 0.46) - margin * 0.7
        let scale = min(avail / 568, area.height / 465, 1.42)
        if scale < 0.44 { return }
        let center = CGPoint(x: area.maxX - margin - avail * 0.5, y: area.midY - 3)
        drawPrint(monument, center: center, dx: 92, dy: -44, width: 335, degrees: 10, scale: scale)
        drawPrint(braies, center: center, dx: -64, dy: 40, width: 392, degrees: -6, scale: scale)
    }

    private func drawPrint(_ image: NSImage, center: CGPoint, dx: CGFloat, dy: CGFloat, width: CGFloat, degrees: CGFloat, scale: CGFloat) {
        let w = width * scale
        let rect = CGRect(x: center.x + dx * scale - w / 2, y: center.y + dy * scale - w * 0.75 / 2, width: w, height: w * 0.75)
        NSGraphicsContext.saveGraphicsState()
        let transform = NSAffineTransform()
        transform.translateX(by: rect.midX, yBy: rect.midY)
        transform.rotate(byDegrees: -degrees)
        transform.translateX(by: -rect.midX, yBy: -rect.midY)
        transform.concat()
        Palette.paper.setFill()
        NSBezierPath(roundedRect: rect, xRadius: 13 * scale, yRadius: 13 * scale).fill()
        image.draw(in: rect.insetBy(dx: 6 * scale, dy: 6 * scale))
        NSGraphicsContext.restoreGraphicsState()
    }

    private func drawViewer(_ layout: OpLayout) {
        Palette.mat.setFill()
        CGRect(layout.stage).fill()
        if compareItem != nil, let compareImage {
            let pinned = CGRect(layout.pinned)
            NSGraphicsContext.saveGraphicsState()
            NSBezierPath(rect: pinned).addClip()
            compareImage.drawFitting(in: pinned.insetBy(dx: 8, dy: 8))
            NSGraphicsContext.restoreGraphicsState()
            Palette.bar.setFill()
            CGRect(x: pinned.maxX, y: pinned.minY, width: 1, height: pinned.height).fill()
        }
        if let image, current?.video != true || playerLayer == nil {
            let dest = editing ? imageRect(layout) : imageRect(layout)
            NSGraphicsContext.saveGraphicsState()
            NSBezierPath(rect: CGRect(layout.image)).addClip()
            let rect = CGRect(dest)
            if view.turns == 0 {
                drawCG(image, in: rect)
            } else {
                NSGraphicsContext.saveGraphicsState()
                let t = NSAffineTransform()
                t.translateX(by: rect.midX, yBy: rect.midY)
                t.rotate(byDegrees: -CGFloat(view.turns) * 90)
                t.translateX(by: -rect.midX, yBy: -rect.midY)
                t.concat()
                let turned = view.turns % 2 == 1
                let drawRect = turned
                    ? CGRect(x: rect.midX - rect.height / 2, y: rect.midY - rect.width / 2, width: rect.height, height: rect.width)
                    : rect
                drawCG(image, in: drawRect)
                NSGraphicsContext.restoreGraphicsState()
            }
            drawStrokes(in: CGRect(dest))
            if cropping { drawCrop(in: CGRect(dest)) }
            NSGraphicsContext.restoreGraphicsState()
        } else if error != nil {
            drawText(current?.video == true ? "Couldn't play the video" : "Couldn't open the image", in: CGRect(x: CGFloat(layout.image.x) + 14, y: CGFloat(layout.image.y + layout.image.h / 2) - 10, width: CGFloat(layout.image.w) - 28, height: 32), size: 21, weight: .semibold, color: Palette.ink, align: .center)
        } else if image == nil {
            drawText("Opening…", in: CGRect(x: CGFloat(layout.image.x), y: CGFloat(layout.image.y + layout.image.h / 2) - 17, width: CGFloat(layout.image.w), height: 34), size: 15, weight: .medium, color: Palette.muted, align: .center)
        }
        if layout.strip.h > 0 { drawStrip(layout) }
        if layout.side.w > 0 { drawInfo(layout) }
        if layout.footer.h > 0 {
            Palette.bar.setFill()
            CGRect(layout.footer).fill()
            if trimming { drawTrimFooter(layout) }
            else if editing { drawEditorFooter(layout) }
            else if current?.video == true { drawVideoFooter(layout) }
            else { drawPhotoFooter(layout) }
        }
    }

    private func drawStrip(_ layout: OpLayout) {
        NSColor(srgbRed: 0x14/255, green: 0x16/255, blue: 0x19/255, alpha: 1).setFill()
        CGRect(layout.strip).fill()
        let pitch: CGFloat = 75
        let cap = max(1, Int((CGFloat(layout.strip.w) - 130) / pitch))
        let count = min(items.count, cap)
        let start = min(max(0, index - count / 2), max(0, items.count - count))
        let x = CGFloat(layout.strip.x + layout.strip.w / 2) - CGFloat(count) * pitch * 0.5
        let cy = CGFloat(layout.strip.y + layout.strip.h / 2)
        iconButton(CGRect(x: x - 46, y: cy - 17, width: 34, height: 34), .prev)
        iconButton(CGRect(x: x + CGFloat(count) * pitch + 12, y: cy - 17, width: 34, height: 34), .next)
        for i in start..<(start + count) {
            let t = CGRect(x: (x + CGFloat(i - start) * pitch + 5).rounded(.down), y: cy - 25, width: 65, height: 50)
            Palette.raised.setFill()
            NSBezierPath(roundedRect: t, xRadius: 5, yRadius: 5).fill()
            if let thumb = thumbs[items[i].url] { drawCG(thumb, in: t) }
            if i == index {
                Palette.accent.setStroke()
                let ring = NSBezierPath(roundedRect: t.insetBy(dx: -2, dy: -2), xRadius: 7, yRadius: 7)
                ring.lineWidth = 2
                ring.stroke()
            }
        }
    }

    private func drawPhotoFooter(_ layout: OpLayout) {
        let r = CGRect(layout.footer)
        let cy = r.midY
        iconButton(CGRect(x: 14, y: cy - 17, width: 34, height: 34), .gallery)
        var x: CGFloat = 54
        if items.count > 1 {
            iconButton(CGRect(x: x, y: cy - 17, width: 34, height: 34), .film, selected: strip)
            x += 43
            if r.width > 765 {
                drawText("\(index + 1)  /  \(items.count)", in: CGRect(x: x + 16, y: r.minY, width: 114, height: r.height), size: 13, weight: .medium, color: Palette.soft)
            }
        }
        if imageSize.width > 0 {
            let compact = r.width < 780
            let labeled = r.width >= 900
            let controls: CGFloat = compact ? 232 : (labeled ? 370 : 318)
            var zx = (r.midX - controls / 2).rounded()
            iconButton(CGRect(x: zx, y: cy - 17, width: 34, height: 34), .minus)
            let scale = op_view_scale(view, layout.image, UInt32(imageSize.width), UInt32(imageSize.height), dpi()) * 100
            let label = scale < 10 ? String(format: "%.1f%%", scale) : String(format: "%.0f%%", scale)
            drawText(label, in: CGRect(x: zx + 35, y: cy - 16, width: 69, height: 32), size: 13, weight: .medium, color: Palette.ink, align: .center)
            iconButton(CGRect(x: zx + 105, y: cy - 17, width: 34, height: 34), .plus)
            zx += 146
            iconButton(CGRect(x: zx, y: cy - 17, width: 34, height: 34), .fit)
            let rotateW: CGFloat = labeled ? 86 : 34
            let rotate = CGRect(x: zx + 53, y: cy - 17, width: rotateW, height: 34)
            if rotate.contains(hover ?? .zero) { Palette.hover.setFill(); NSBezierPath(roundedRect: rotate, xRadius: 7, yRadius: 7).fill() }
            Icons.draw(.rotate, at: CGPoint(x: rotate.minX + 17, y: cy), size: 20.5, color: Palette.soft)
            if labeled {
                drawText("Rotate", in: CGRect(x: rotate.minX + 33, y: cy - 13, width: 49, height: 26), size: 13, weight: .medium, color: Palette.soft)
            }
            if !compact {
                iconButton(CGRect(x: zx + (labeled ? 52 : 0) + 93, y: cy - 17, width: 34, height: 34), .crop)
                iconButton(CGRect(x: zx + (labeled ? 52 : 0) + 133, y: cy - 17, width: 34, height: 34), .compare)
            }
            if r.width >= 980 {
                let turned = view.turns % 2 == 1
                let dims = turned ? "\(Int(imageSize.height)) × \(Int(imageSize.width))" : "\(Int(imageSize.width)) × \(Int(imageSize.height))"
                drawText(dims, in: CGRect(x: r.width - 250, y: r.minY, width: 144, height: r.height), size: 12.5, weight: .regular, color: Palette.muted, align: .right)
            }
        }
        iconButton(CGRect(x: r.width - 90, y: cy - 17, width: 34, height: 34), .slide)
        iconButton(CGRect(x: r.width - 49, y: cy - 17, width: 34, height: 34), .full)
    }

    private func drawVideoFooter(_ layout: OpLayout) {
        let r = CGRect(layout.footer)
        let cy = r.minY + 45
        let seek = CGRect(x: 22, y: r.minY + 2, width: r.width - 44, height: 20)
        let duration = player?.currentItem?.duration.seconds ?? 0
        let pos = player?.currentTime().seconds ?? 0
        let progress = duration > 0 ? CGFloat(pos / duration) : 0
        Palette.track.setFill()
        CGRect(x: seek.minX, y: seek.midY - 1.5, width: seek.width, height: 3).fill()
        Palette.accent.setFill()
        CGRect(x: seek.minX, y: seek.midY - 1.5, width: seek.width * progress, height: 3).fill()
        NSBezierPath(ovalIn: CGRect(x: seek.minX + seek.width * progress - 4.5, y: seek.midY - 4.5, width: 9, height: 9)).fill()
        iconButton(CGRect(x: 13, y: cy - 17, width: 34, height: 34), player?.isMuted == true ? .muted : .speaker)
        drawText("\(clock(pos)) / \(clock(duration))", in: CGRect(x: 54, y: cy - 14, width: 160, height: 28), size: 13, weight: .regular, color: Palette.soft, mono: true)
        let cx = r.midX
        iconButton(CGRect(x: cx - 75, y: cy - 20, width: 40, height: 40), .skipBack)
        let play = CGRect(x: cx - 20, y: cy - 20, width: 40, height: 40)
        Palette.accent.setFill()
        NSBezierPath(ovalIn: play).fill()
        Icons.draw(playing ? .pause : .play, at: CGPoint(x: play.midX, y: play.midY), size: 22, color: Palette.onAccent)
        iconButton(CGRect(x: cx + 35, y: cy - 20, width: 40, height: 40), .skipAhead)
        let fullX = r.width - 49
        iconButton(CGRect(x: fullX, y: cy - 17, width: 34, height: 34), .full)
        let speedRect = CGRect(x: fullX - 87, y: cy - 16, width: 74, height: 32)
        let accent = abs(speed - 1) > 0.01 || speedMenu
        (speedRect.contains(hover ?? .zero) ? Palette.hover : (accent ? Palette.selected : Palette.raised)).setFill()
        NSBezierPath(roundedRect: speedRect, xRadius: 7, yRadius: 7).fill()
        let ink = accent ? Palette.accent : Palette.ink
        drawText(rateLabel(UInt16((speed * 100).rounded())), in: CGRect(x: speedRect.minX + 2, y: speedRect.minY, width: 52, height: speedRect.height), size: 13.5, weight: .medium, color: ink, align: .center)
        Icons.draw(.down, at: CGPoint(x: speedRect.maxX - 14, y: cy), size: 13, color: ink)
        iconButton(CGRect(x: speedRect.minX - 47, y: cy - 17, width: 34, height: 34), .loop, selected: looping)
    }

    func rateLabel(_ percent: UInt16) -> String {
        String(format: "%g×", Double(percent) / 100)
    }

    func drawSpeedMenu() {
        let row: CGFloat = 33
        let h = row * CGFloat(rates.count) + 51
        let menu = CGRect(x: bounds.width - 254, y: max(8, bounds.height - 74 - h - 4), width: 196, height: h)
        Palette.panel.setFill()
        NSBezierPath(roundedRect: menu, xRadius: 10, yRadius: 10).fill()
        drawText("Playback speed", in: CGRect(x: menu.minX + 16, y: menu.minY + 6, width: menu.width - 24, height: 32), size: 13.5, weight: .medium, color: Palette.ink)
        let current = UInt16((speed * 100).rounded())
        for (i, rate) in rates.enumerated() {
            let b = CGRect(x: menu.minX + 7, y: menu.minY + 43 + CGFloat(i) * row, width: menu.width - 14, height: row - 1)
            let selected = current == rate
            if b.contains(hover ?? .zero) || selected {
                (b.contains(hover ?? .zero) ? Palette.hover : Palette.selected).setFill()
                NSBezierPath(roundedRect: b, xRadius: 6, yRadius: 6).fill()
            }
            if selected { Icons.draw(.check, at: CGPoint(x: b.minX + 17, y: b.midY), size: 16, color: Palette.accent) }
            let color = selected ? Palette.accent : Palette.ink
            drawText(rateLabel(rate), in: CGRect(x: b.minX + 35, y: b.minY, width: 58, height: b.height), size: 13.5, weight: .medium, color: color)
            if rate == 100 {
                drawText("Normal", in: CGRect(x: b.minX + 92, y: b.minY, width: b.width - 104, height: b.height), size: 13, weight: .regular, color: color, align: .right)
            }
        }
    }

    private func drawGrid(_ layout: OpLayout) {
        drawText("Gallery", in: CGRect(x: 26, y: 70, width: 200, height: 36), size: 28, weight: .semibold, color: Palette.ink)
        let cols = max(1, Int(layout.cols))
        for (i, item) in items.enumerated() {
            let col = i % cols
            let row = i / cols
            let cell = CGRect(
                x: CGFloat(layout.grid_area.x) + CGFloat(col) * CGFloat(layout.cell),
                y: CGFloat(layout.grid_area.y) + CGFloat(row) * CGFloat(layout.row) - galleryScroll,
                width: CGFloat(layout.cell) - 12,
                height: CGFloat(layout.row) - 12
            )
            if cell.maxY < 0 || cell.minY > bounds.height { continue }
            Palette.raised.setFill()
            NSBezierPath(roundedRect: cell, xRadius: 8, yRadius: 8).fill()
            if let thumb = thumbs[item.url] { drawCG(thumb, in: cell.insetBy(dx: 0, dy: 0)) }
            drawText(item.name, in: CGRect(x: cell.minX, y: cell.maxY - 22, width: cell.width, height: 20), size: 12, weight: .medium, color: Palette.soft)
        }
    }

    private func drawInfo(_ layout: OpLayout) {
        Palette.panel.setFill()
        CGRect(layout.side).fill()
        guard let item = current else { return }
        drawText(item.name, in: CGRect(x: CGFloat(layout.side.x) + 18, y: CGFloat(layout.side.y) + 18, width: CGFloat(layout.side.w) - 36, height: 28), size: 15, weight: .semibold, color: Palette.ink)
        let dims = imageSize.width > 0 ? "\(Int(imageSize.width)) × \(Int(imageSize.height))" : "—"
        drawText(dims, in: CGRect(x: CGFloat(layout.side.x) + 18, y: CGFloat(layout.side.y) + 52, width: CGFloat(layout.side.w) - 36, height: 22), size: 13, weight: .regular, color: Palette.muted)
        drawText(item.url.path, in: CGRect(x: CGFloat(layout.side.x) + 18, y: CGFloat(layout.side.y) + 80, width: CGFloat(layout.side.w) - 36, height: 60), size: 12, weight: .regular, color: Palette.soft)
    }

    private func drawTop(_ layout: OpLayout) {
        guard layout.top.h > 0 else { return }
        Palette.bar.setFill()
        CGRect(layout.top).fill()
        NSColor(srgbRed: 0x29/255, green: 0x2c/255, blue: 0x30/255, alpha: 1).setFill()
        CGRect(x: 0, y: 51, width: bounds.width, height: 1).fill()
        let cy: CGFloat = 26
        if mode == .home {
            if homeLogo == nil { homeLogo = NSImage(contentsOfFile: Bundle.main.path(forResource: "openphotos", ofType: "png") ?? "") }
            if let logo = homeLogo {
                logo.draw(in: CGRect(x: 17, y: cy - 13, width: 26, height: 26))
            }
            drawText("OpenPhotos", in: CGRect(x: 53, y: 0, width: 140, height: 51), size: 18.5, weight: .bold, color: Palette.ink)
        } else {
            iconButton(CGRect(x: 12, y: cy - 17, width: 34, height: 34), .home)
            iconButton(CGRect(x: 51, y: cy - 17, width: 34, height: 34), mode == .view ? .folder : .photo)
            if mode == .view && !editing && !trimming {
                let title = current?.video == true ? "Trim" : "Edit"
                let edit = CGRect(x: 109, y: cy - 16, width: 82, height: 32)
                Palette.selected.setFill()
                NSBezierPath(roundedRect: edit, xRadius: 7, yRadius: 7).fill()
                Icons.draw(current?.video == true ? .film : .edit, at: CGPoint(x: edit.minX + 21, y: cy), size: 17, color: Palette.accent)
                drawText(title, in: CGRect(x: edit.minX + 37, y: cy - 12, width: 42, height: 24), size: 13.5, weight: .medium, color: Palette.accent)
            }
            let title = mode == .view ? (current?.name ?? "OpenPhotos") : "Gallery"
            drawText(title, in: CGRect(x: bounds.midX - 180, y: 0, width: 360, height: 51), size: 14, weight: .medium, color: Palette.ink, align: .center)
            if editing || trimming {
                Palette.raised.setFill()
                NSBezierPath(roundedRect: CGRect(x: 14, y: 9, width: 77, height: 34), xRadius: 8, yRadius: 8).fill()
                drawText("Cancel", in: CGRect(x: 14, y: 9, width: 77, height: 34), size: 13.5, weight: .medium, color: Palette.ink, align: .center)
                let save = saveCopyRect()
                Palette.accent.setFill()
                NSBezierPath(roundedRect: save, xRadius: 8, yRadius: 8).fill()
                drawText("Save a copy", in: save, size: 13.5, weight: .medium, color: Palette.onAccent, align: .center)
            }
        }
        var x = bounds.width
        for icon in [Icon.close, .maximize, .minimize] {
            x -= 45
            let b = CGRect(x: x, y: 0, width: 45, height: 51)
            if b.contains(hover ?? CGPoint(x: -1, y: -1)) {
                (icon == .close ? Palette.close : Palette.hover).setFill()
                b.fill()
            }
            Icons.draw(icon, at: CGPoint(x: b.midX, y: b.midY), size: icon == .close ? 17 : 14.5, color: Palette.soft)
        }
        x -= 8
        if mode == .home {
            iconButton(CGRect(x: x - 42, y: cy - 17, width: 34, height: 34), .keyboard)
        } else if mode == .view && !editing && !trimming {
            iconButton(CGRect(x: x - 42, y: cy - 17, width: 34, height: 34), .more)
            iconButton(CGRect(x: x - 80, y: cy - 17, width: 34, height: 34), .info, selected: info)
            let starred = current.map { favorites.contains($0.url.path) } ?? false
            heartButton(CGRect(x: x - 118, y: cy - 17, width: 34, height: 34), filled: starred)
        }
    }

    func saveCopyRect() -> CGRect {
        CGRect(x: bounds.width - 143 - 120, y: 9, width: 120, height: 34)
    }

    func headerButtonRect(offset: CGFloat) -> CGRect {
        CGRect(x: bounds.width - 135 - 8 - offset, y: 9, width: 34, height: 34)
    }

    func iconButton(_ rect: CGRect, _ icon: Icon, selected: Bool = false) {
        let hot = rect.contains(hover ?? CGPoint(x: -1, y: -1))
        if hot || selected {
            (selected ? Palette.selected : Palette.hover).setFill()
            NSBezierPath(roundedRect: rect, xRadius: 7, yRadius: 7).fill()
        }
        let color = selected ? Palette.accent : (hot ? Palette.ink : Palette.soft)
        Icons.draw(icon, at: CGPoint(x: rect.midX, y: rect.midY), size: 19, color: color)
    }

    func heartButton(_ rect: CGRect, filled: Bool) {
        let hot = rect.contains(hover ?? CGPoint(x: -1, y: -1))
        let color = filled ? Palette.accent : (hot ? Palette.ink : Palette.soft)
        Icons.draw(filled ? .heartFull : .heart, at: CGPoint(x: rect.midX, y: rect.midY), size: hot ? 21 : 19, color: color)
    }

    private func drawLabelButton(_ rect: CGRect, title: String, icon: Icon, primary: Bool) {
        (primary ? Palette.accent : Palette.raised).setFill()
        NSBezierPath(roundedRect: rect, xRadius: 8, yRadius: 8).fill()
        let color = primary ? Palette.onAccent : Palette.ink
        Icons.draw(icon, at: CGPoint(x: rect.minX + 22, y: rect.midY), size: 18, color: color)
        drawText(title, in: CGRect(x: rect.minX + 40, y: rect.minY, width: rect.width - 48, height: rect.height), size: 13.5, weight: .medium, color: color)
    }

    private func drawKeycap(_ rect: CGRect, _ text: String) {
        Palette.raised.setFill()
        NSBezierPath(roundedRect: rect, xRadius: 5, yRadius: 5).fill()
        drawText(text, in: rect, size: 11, weight: .medium, color: Palette.muted, align: .center)
    }

    func drawText(_ text: String, in rect: CGRect, size: CGFloat, weight: NSFont.Weight, color: NSColor, align: NSTextAlignment = .left, mono: Bool = false) {
        let font = mono ? NSFont.monospacedSystemFont(ofSize: size, weight: weight) : NSFont.systemFont(ofSize: size, weight: weight)
        let style = NSMutableParagraphStyle()
        style.alignment = align
        style.lineBreakMode = .byTruncatingMiddle
        let attrs: [NSAttributedString.Key: Any] = [.font: font, .foregroundColor: color, .paragraphStyle: style]
        let h = (text as NSString).size(withAttributes: attrs).height
        (text as NSString).draw(in: CGRect(x: rect.minX, y: rect.midY - h / 2, width: rect.width, height: h + 2), withAttributes: attrs)
    }

    func drawCG(_ image: CGImage, in rect: CGRect) {
        guard let ctx = NSGraphicsContext.current?.cgContext else { return }
        ctx.saveGState()
        ctx.translateBy(x: rect.minX, y: rect.maxY)
        ctx.scaleBy(x: 1, y: -1)
        ctx.draw(image, in: CGRect(x: 0, y: 0, width: rect.width, height: rect.height))
        ctx.restoreGState()
    }

    private func clock(_ seconds: Double) -> String {
        guard seconds.isFinite else { return "0:00" }
        let total = Int(seconds.rounded())
        return String(format: "%d:%02d", total / 60, total % 60)
    }

    override func mouseMoved(with event: NSEvent) {
        let next = convert(event.locationInWindow, from: nil)
        let previous = hover
        hover = next
        if previous == nil || hoveredControl(previous!) != hoveredControl(next) {
            needsDisplay = true
        }
    }

    private func hoveredControl(_ point: CGPoint) -> String {
        "\(Int(point.x / 8)):\(Int(point.y / 8))"
    }

    override func mouseDown(with event: NSEvent) {
        let p = convert(event.locationInWindow, from: nil)
        dragStart = p
        dragMoved = false
        if speedMenu, handleSpeedClick(p) { return }
        if handleEditorClick(p) { return }
        if editing && cropping { beginCropDrag(at: p); return }
        if editing && !cropping { beginStroke(at: p); return }
        if trimming, beginTrimDrag(at: p) { return }
        if handleClick(p, count: event.clickCount) { return }
    }

    override func mouseDragged(with event: NSEvent) {
        let p = convert(event.locationInWindow, from: nil)
        if seeking { seek(to: p); return }
        if cropDrag != nil { updateCropDrag(at: p); return }
        if trimDrag != nil { updateTrimDrag(at: p); return }
        if editing && !cropping { continueStroke(at: p); return }
        guard mode == .view, let start = dragStart else { return }
        let dx = p.x - start.x
        let dy = p.y - start.y
        if hypot(dx, dy) > 2 { dragMoved = true }
        let layout = layoutState()
        view = op_view_drag(view, layout.image, imageRect(layout), Float(dx), Float(dy))
        dragStart = p
        needsDisplay = true
    }

    override func mouseUp(with event: NSEvent) {
        if seeking {
            seek(to: convert(event.locationInWindow, from: nil), precise: true)
            seeking = false
        }
        cropDrag = nil
        trimDrag = nil
        if activeStroke != nil { endStroke() }
        dragStart = nil
    }

    override func scrollWheel(with event: NSEvent) {
        if mode == .grid {
            let layout = layoutState()
            let maxScroll = max(0, CGFloat(layout.total) - CGFloat(layout.grid_area.h))
            galleryScroll = min(max(galleryScroll - event.scrollingDeltaY, 0), maxScroll)
            needsDisplay = true
            requestVisibleThumbs()
            return
        }
        guard mode == .view, imageSize.width > 0 else { return }
        let p = convert(event.locationInWindow, from: nil)
        let layout = layoutState()
        let current = op_view_scale(view, layout.image, UInt32(imageSize.width), UInt32(imageSize.height), dpi())
        let factor: Float = event.scrollingDeltaY > 0 ? 1.12 : 1 / 1.12
        view = op_view_zoom_at(view, layout.image, UInt32(imageSize.width), UInt32(imageSize.height), dpi(), Float(p.x), Float(p.y), current * factor)
        needsDisplay = true
        requestSharperPhoto()
    }

    override func magnify(with event: NSEvent) {
        guard mode == .view, imageSize.width > 0 else { return }
        let p = convert(event.locationInWindow, from: nil)
        let layout = layoutState()
        let current = op_view_scale(view, layout.image, UInt32(imageSize.width), UInt32(imageSize.height), dpi())
        view = op_view_zoom_at(view, layout.image, UInt32(imageSize.width), UInt32(imageSize.height), dpi(), Float(p.x), Float(p.y), current * Float(1 + event.magnification))
        needsDisplay = true
        requestSharperPhoto()
    }

    private func requestSharperPhoto() {
        guard let item = current, !item.video, let image else { return }
        let layout = layoutState()
        let drawn = imageRect(layout)
        let needed = Int(ceil(CGFloat(max(drawn.w, drawn.h)) * CGFloat(dpi())))
        guard needed > max(image.width, image.height) + 8 else { return }
        let generation = loadGeneration
        let url = item.url
        let area = layout.image
        let zoom = view.has_zoom == 0 ? nil : CGFloat(view.zoom)
        let scale = CGFloat(dpi())
        DispatchQueue.global(qos: .userInitiated).async { [weak self] in
            let loaded = Media.loadPhoto(url: url, areaWidth: CGFloat(area.w), areaHeight: CGFloat(area.h), scale: scale, zoom: zoom)
            DispatchQueue.main.async {
                guard let self, self.loadGeneration == generation, self.current?.url == url, let loaded else { return }
                if let current = self.image, max(current.width, current.height) > max(loaded.image.width, loaded.image.height) { return }
                self.image = loaded.image
                self.needsDisplay = true
            }
        }
    }

    @discardableResult
    private func handleClick(_ p: CGPoint, count: Int) -> Bool {
        let w = bounds.width
        if p.y < 52 {
            if p.x > w - 45 { window?.performClose(nil); return true }
            if p.x > w - 90 { window?.zoom(nil); return true }
            if p.x > w - 135 { window?.miniaturize(nil); return true }
            if editing || trimming { return false }
            if mode != .home && p.x < 50 {
                guard allowNavigation() else { return true }
                mode = .home; player?.pause(); needsDisplay = true; return true
            }
            if mode != .home && p.x < 90 { if allowNavigation() { onOpenFile?() }; return true }
            if mode == .view && headerButtonRect(offset: 80).contains(p) { info.toggle(); needsDisplay = true; return true }
            if mode == .view && headerButtonRect(offset: 118).contains(p), let path = current?.url.path {
                rememberFavorite(path)
                return true
            }
        }
        if mode == .home {
            let x = min(max(bounds.width * 0.075, 34), 130)
            let area = CGRect(x: 0, y: 52, width: bounds.width, height: max(190, bounds.height - 52 - 82))
            let heading: CGFloat = bounds.width < 980 ? 34 : 46
            let y = area.midY - 114
            let actions = y + heading + 22 + 58
            if CGRect(x: x, y: actions, width: 154, height: 44).contains(p) { onOpenFile?(); return true }
            if CGRect(x: x + 165, y: actions, width: 157, height: 44).contains(p) { onOpenFolder?(); return true }
        }
        if mode == .grid {
            let layout = layoutState()
            let cols = max(1, Int(layout.cols))
            for (i, _) in items.enumerated() {
                let col = i % cols
                let row = i / cols
                let cell = CGRect(x: CGFloat(layout.grid_area.x) + CGFloat(col) * CGFloat(layout.cell), y: CGFloat(layout.grid_area.y) + CGFloat(row) * CGFloat(layout.row) - galleryScroll, width: CGFloat(layout.cell) - 12, height: CGFloat(layout.row) - 12)
                if cell.contains(p), allowNavigation() { index = i; mode = .view; showCurrent(); return true }
            }
        }
        if mode == .view {
            let layout = layoutState()
            let footer = CGRect(layout.footer)
            if footer.contains(p) {
                if current?.video == true {
                    return handleVideoFooter(p, footer)
                }
                if p.x < 48 { mode = .grid; needsDisplay = true; return true }
                if items.count > 1 && p.x < 90 { strip.toggle(); needsDisplay = true; return true }
                if imageSize.width > 0 {
                    let compact = footer.width < 780
                    let labeled = footer.width >= 900
                    let controls: CGFloat = compact ? 232 : (labeled ? 370 : 318)
                    let zx = (footer.midX - controls / 2).rounded()
                    let scale = op_view_scale(view, layout.image, UInt32(imageSize.width), UInt32(imageSize.height), dpi())
                    if CGRect(x: zx, y: footer.midY - 17, width: 34, height: 34).contains(p) {
                        view = op_view_zoom_at(view, layout.image, UInt32(imageSize.width), UInt32(imageSize.height), dpi(), Float(layout.image.cx), Float(layout.image.cy), scale / 1.25)
                    } else if CGRect(x: zx + 105, y: footer.midY - 17, width: 34, height: 34).contains(p) {
                        view = op_view_zoom_at(view, layout.image, UInt32(imageSize.width), UInt32(imageSize.height), dpi(), Float(layout.image.cx), Float(layout.image.cy), scale * 1.25)
                    } else if CGRect(x: zx + 146, y: footer.midY - 17, width: 34, height: 34).contains(p) {
                        view = op_view_fit(view)
                    } else if CGRect(x: zx + 199, y: footer.midY - 17, width: labeled ? 86 : 34, height: 34).contains(p) {
                        view = op_view_rotate(view, 1)
                    } else if !compact && CGRect(x: zx + 146 + (labeled ? 52 : 0) + 93, y: footer.midY - 17, width: 34, height: 34).contains(p) {
                        beginEdit()
                        cropping = true
                    } else if !compact && CGRect(x: zx + 146 + (labeled ? 52 : 0) + 133, y: footer.midY - 17, width: 34, height: 34).contains(p) {
                        toggleCompare()
                    } else if CGRect(x: footer.width - 90, y: footer.midY - 17, width: 34, height: 34).contains(p) {
                        toggleSlideshow()
                    } else if p.x > footer.width - 66 {
                        window?.toggleFullScreen(nil)
                    }
                    needsDisplay = true
                    return true
                }
            }
            if layout.strip.h > 0 && CGRect(layout.strip).contains(p) {
                let pitch: CGFloat = 75
                let cap = max(1, Int((CGFloat(layout.strip.w) - 130) / pitch))
                let shown = min(items.count, cap)
                let start = min(max(0, index - shown / 2), max(0, items.count - shown))
                let x = CGFloat(layout.strip.w / 2) - CGFloat(shown) * pitch * 0.5
                if p.x < x - 10 { step(-1); return true }
                if p.x > x + CGFloat(shown) * pitch { step(1); return true }
                let i = start + Int((p.x - x) / pitch)
                if items.indices.contains(i), allowNavigation() { index = i; showCurrent() }
                return true
            }
            if count == 2 && current?.video != true {
                window?.toggleFullScreen(nil)
                return true
            }
            if current?.video == true && !dragMoved {
                togglePlay()
                return true
            }
        }
        return false
    }

    func togglePlay() {
        guard let player else { return }
        if playing { player.pause() } else { player.play(); player.rate = speed }
        playing.toggle()
        needsDisplay = true
    }

    func handleVideoFooter(_ p: CGPoint, _ footer: CGRect) -> Bool {
        let cy = footer.minY + 45
        let seekBar = CGRect(x: 22, y: footer.minY + 2, width: footer.width - 44, height: 20)
        if seekBar.contains(p) {
            seeking = true
            seek(to: p)
            return true
        }
        if CGRect(x: 13, y: cy - 17, width: 34, height: 34).contains(p) {
            player?.isMuted.toggle()
            needsDisplay = true
            return true
        }
        if CGRect(x: footer.midX - 75, y: cy - 20, width: 40, height: 40).contains(p) { seek(-10); return true }
        if CGRect(x: footer.midX - 20, y: cy - 20, width: 40, height: 40).contains(p) { togglePlay(); return true }
        if CGRect(x: footer.midX + 35, y: cy - 20, width: 40, height: 40).contains(p) { seek(10); return true }
        let fullX = footer.width - 49
        if CGRect(x: fullX, y: cy - 17, width: 34, height: 34).contains(p) {
            window?.toggleFullScreen(nil)
            return true
        }
        let speedRect = CGRect(x: fullX - 87, y: cy - 16, width: 74, height: 32)
        if speedRect.contains(p) {
            speedMenu.toggle()
            needsDisplay = true
            return true
        }
        if CGRect(x: speedRect.minX - 47, y: cy - 17, width: 34, height: 34).contains(p) {
            looping.toggle()
            needsDisplay = true
            return true
        }
        return true
    }

    func handleSpeedClick(_ p: CGPoint) -> Bool {
        let row: CGFloat = 33
        let h = row * CGFloat(rates.count) + 51
        let menu = CGRect(x: bounds.width - 254, y: max(8, bounds.height - 74 - h - 4), width: 196, height: h)
        if menu.contains(p) {
            for (i, rate) in rates.enumerated() {
                let b = CGRect(x: menu.minX + 7, y: menu.minY + 43 + CGFloat(i) * row, width: menu.width - 14, height: row - 1)
                if b.contains(p) { applySpeed(Float(rate) / 100) }
            }
            return true
        }
        speedMenu = false
        needsDisplay = true
        return false
    }

    func applySpeed(_ rate: Float) {
        speed = rate
        player?.defaultRate = rate
        if playing { player?.rate = rate }
        speedMenu = false
        needsDisplay = true
    }

    func seek(to point: CGPoint, precise: Bool = false) {
        guard let player, let duration = player.currentItem?.duration.seconds, duration > 0 else { return }
        let layout = layoutState()
        let width = max(CGFloat(layout.footer.w) - 44, 1)
        let fraction = min(max((point.x - 22) / width, 0), 1)
        let tolerance = precise ? CMTime.zero : CMTime(seconds: 0.15, preferredTimescale: 600)
        player.seek(to: CMTime(seconds: Double(fraction) * duration, preferredTimescale: 600), toleranceBefore: tolerance, toleranceAfter: tolerance)
        needsDisplay = true
    }

    override func keyDown(with event: NSEvent) {
        let chars = event.charactersIgnoringModifiers ?? ""
        let cmd = event.modifierFlags.contains(.command)
        if cmd && (chars == "c" || chars == "C") { return }
        if cmd && (chars == "l" || chars == "L") { return }
        switch chars {
        case "\u{1b}":
            if help { help = false; needsDisplay = true }
            else if speedMenu { speedMenu = false; needsDisplay = true }
            else if exporting { PhotoExport.cancelExport(); exporting = false; toast = "Export cancelled"; needsDisplay = true }
            else if editing || trimming { requestLeave(nil) }
            else if mode != .home, allowNavigation() { mode = mode == .view ? .grid : .home; needsDisplay = true }
        case "c", "C":
            if !editing { toggleCompare() }
        case "x", "X":
            if mode == .view, current?.video != true {
                if !editing { beginEdit() }
                cropping = true
                needsDisplay = true
            }
        case "g", "G":
            if !items.isEmpty { mode = mode == .grid ? .view : .grid; needsDisplay = true }
        case "f", "F":
            view = op_view_fit(view); needsDisplay = true
        case "1":
            if imageSize.width > 0 {
                let layout = layoutState()
                view = op_view_zoom_at(view, layout.image, UInt32(imageSize.width), UInt32(imageSize.height), dpi(), Float(layout.image.cx), Float(layout.image.cy), 1)
                needsDisplay = true
            }
        case "r":
            view = op_view_rotate(view, event.modifierFlags.contains(.shift) ? 0 : 1); needsDisplay = true
        case "R":
            view = op_view_rotate(view, 0); needsDisplay = true
        case "t", "T":
            strip.toggle(); needsDisplay = true
        case "i", "I":
            if trimming {
                trimStart = min(player?.currentTime().seconds ?? trimStart, trimEnd - 0.1)
                needsDisplay = true
            } else { info.toggle(); needsDisplay = true }
        case "o", "O":
            if trimming {
                trimEnd = max(player?.currentTime().seconds ?? trimEnd, trimStart + 0.1)
                needsDisplay = true
            }
        case "0":
            if trimming {
                trimStart = 0
                trimEnd = player?.currentItem?.duration.seconds ?? trimEnd
                needsDisplay = true
            }
        case "v":
            if cmd { pasteFromClipboard(); return }
            if current?.video == true { speedMenu.toggle(); needsDisplay = true }
        case "V":
            if cmd { pasteFromClipboard(); return }
            if current?.video == true { applySpeed(1) }
        case "l", "L":
            if current?.video == true { looping.toggle(); needsDisplay = true }
        case "m", "M":
            if current?.video == true { player?.isMuted.toggle(); needsDisplay = true }
        case "a", "A":
            if editing { return }
            if let path = current?.url.path {
                rememberFavorite(path)
            }
        case " ":
            if trimming { previewTrim() }
            else if current?.video == true { togglePlay() }
        case String(UnicodeScalar(NSLeftArrowFunctionKey)!):
            if cmd, current?.video == true { seek(-5) } else { step(-1) }
        case String(UnicodeScalar(NSRightArrowFunctionKey)!):
            if cmd, current?.video == true { seek(5) } else { step(1) }
        default:
            if cmd && chars == "s", editing || trimming { saveEdit() }
            else if cmd && chars == "o" { event.modifierFlags.contains(.shift) ? onOpenFolder?() : onOpenFile?() }
            else if cmd && chars == "e" { beginEdit() }
            else if cmd && chars == "z" {
                if event.modifierFlags.contains(.shift) {
                    if let stroke = redoStrokes.popLast() { strokes.append(stroke) }
                } else if let stroke = strokes.popLast() { redoStrokes.append(stroke) }
                needsDisplay = true
            } else if cmd && chars == "v" { pasteFromClipboard() }
            else if chars == "\u{f704}" { help.toggle(); needsDisplay = true }
            else if chars == "\u{f708}" { toggleSlideshow() }
            else { super.keyDown(with: event) }
        }
    }

    private func seek(_ delta: Double) {
        guard let player else { return }
        let duration = player.currentItem?.duration.seconds ?? 0
        let t = player.currentTime().seconds + delta
        let limit = duration.isFinite ? duration : t
        player.seek(to: CMTime(seconds: min(max(0, t), max(limit, 0)), preferredTimescale: 600), toleranceBefore: .zero, toleranceAfter: .zero)
        needsDisplay = true
    }
}

extension CGRect {
    init(_ r: OpRect) { self.init(x: CGFloat(r.x), y: CGFloat(r.y), width: CGFloat(r.w), height: CGFloat(r.h)) }
}

extension OpRect {
    var cx: Float { x + w / 2 }
    var cy: Float { y + h / 2 }
}

enum Palette {
    static let bg = NSColor(srgbRed: 0x10/255, green: 0x13/255, blue: 0x16/255, alpha: 1)
    static let mat = NSColor(srgbRed: 0x09/255, green: 0x0b/255, blue: 0x0d/255, alpha: 1)
    static let bar = NSColor(srgbRed: 0x17/255, green: 0x1b/255, blue: 0x1f/255, alpha: 1)
    static let panel = NSColor(srgbRed: 0x1c/255, green: 0x21/255, blue: 0x26/255, alpha: 1)
    static let raised = NSColor(srgbRed: 0x28/255, green: 0x2e/255, blue: 0x34/255, alpha: 1)
    static let hover = NSColor(srgbRed: 0x33/255, green: 0x3b/255, blue: 0x43/255, alpha: 1)
    static let ink = NSColor(srgbRed: 0xf4/255, green: 0xf7/255, blue: 0xf8/255, alpha: 1)
    static let soft = NSColor(srgbRed: 0xc4/255, green: 0xcd/255, blue: 0xd3/255, alpha: 1)
    static let muted = NSColor(srgbRed: 0x99/255, green: 0xa5/255, blue: 0xaf/255, alpha: 1)
    static let accent = NSColor(srgbRed: 0x74/255, green: 0xe7/255, blue: 0xd6/255, alpha: 1)
    static let onAccent = NSColor(srgbRed: 0x09/255, green: 0x2a/255, blue: 0x28/255, alpha: 1)
    static let selected = NSColor(srgbRed: 0x1c/255, green: 0x39/255, blue: 0x39/255, alpha: 1)
    static let paper = NSColor(srgbRed: 0xf5/255, green: 0xf6/255, blue: 0xf1/255, alpha: 1)
    static let close = NSColor(srgbRed: 0xc4/255, green: 0x2b/255, blue: 0x32/255, alpha: 1)
    static let track = NSColor(srgbRed: 0x53/255, green: 0x59/255, blue: 0x61/255, alpha: 1)
}
