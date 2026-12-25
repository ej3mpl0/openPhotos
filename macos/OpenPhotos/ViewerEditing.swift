import AppKit
import AVFoundation
import UniformTypeIdentifiers

extension ViewerView {
    func beginEdit() {
        guard mode == .view, current != nil else { return }
        if editing || trimming { return }
        editURL = current?.url
        editSession = UUID()
        editTurns = view.turns
        saving = false
        if current?.video == true {
            trimming = true
            editing = false
            let duration = player?.currentItem?.duration.seconds ?? 0
            trimStart = 0
            trimEnd = duration.isFinite && duration > 0 ? duration : 0
            hasAudio = current.map { PhotoExport.hasAudio($0.url) } ?? false
            keepAudio = hasAudio
            player?.pause()
            playing = false
            loadTrimFrames()
            if trimEnd <= 0 { refreshTrimDuration() }
        } else {
            editing = true
            trimming = false
            cropping = false
            cropSession = false
            strokes = []
            redoStrokes = []
            cropRatio = nil
            crop = CGRect(x: 0, y: 0, width: 1, height: 1)
            swatch = 0
            let edge = max(imageSize.width, imageSize.height)
            inkWidth = min(max((edge / 220).rounded(), 2), 64)
        }
        needsDisplay = true
    }

    func cancelEdit() {
        editing = false
        trimming = false
        cropping = false
        cropSession = false
        trimFrames = []
        activeStroke = nil
        if exporting { PhotoExport.cancelExport(); exporting = false }
        view.turns = editTurns
        editURL = nil
        saving = false
        pendingLeave = nil
        cropDrag = nil
        trimDrag = nil
        needsDisplay = true
    }

    func drawStrokes(in dest: CGRect) {
        guard editing, imageSize.width > 0 else { return }
        guard let ctx = NSGraphicsContext.current?.cgContext else { return }
        ctx.saveGState()
        ctx.translateBy(x: dest.minX, y: dest.minY)
        let turned = view.turns % 2 == 1
        let width = turned ? imageSize.height : imageSize.width
        let height = turned ? imageSize.width : imageSize.height
        ctx.scaleBy(x: dest.width / max(width, 1), y: dest.height / max(height, 1))
        for stroke in strokes { PhotoExport.paint(stroke, in: ctx) }
        if let activeStroke { PhotoExport.paint(activeStroke, in: ctx) }
        ctx.restoreGState()
    }

    func drawCrop(in dest: CGRect) {
        let rect = CGRect(
            x: dest.minX + crop.minX * dest.width,
            y: dest.minY + crop.minY * dest.height,
            width: crop.width * dest.width,
            height: crop.height * dest.height
        )
        NSColor(srgbRed: 0, green: 0, blue: 0, alpha: 0.45).setFill()
        CGRect(x: dest.minX, y: dest.minY, width: dest.width, height: rect.minY - dest.minY).fill()
        CGRect(x: dest.minX, y: rect.maxY, width: dest.width, height: dest.maxY - rect.maxY).fill()
        CGRect(x: dest.minX, y: rect.minY, width: rect.minX - dest.minX, height: rect.height).fill()
        CGRect(x: rect.maxX, y: rect.minY, width: dest.maxX - rect.maxX, height: rect.height).fill()
        Palette.ink.setStroke()
        let path = NSBezierPath(rect: rect)
        path.lineWidth = 1.4
        path.stroke()
    }

    func drawEditorFooter(_ layout: OpLayout) {
        let y = CGFloat(layout.footer.y)
        if cropping {
            let labels = ["Free", "1:1", "4:3", "3:2", "16:9"]
            for (i, label) in labels.enumerated() {
                drawText(label, in: CGRect(x: 16 + CGFloat(i) * 52, y: y + 14, width: 48, height: 34), size: 12, weight: .medium, color: cropRatioLabel == label ? Palette.accent : Palette.soft, align: .center)
            }
        } else {
            let tools: [(DrawTool, Icon)] = [(.pen, .edit), (.marker, .edit), (.arrow, .next), (.box, .crop), (.oval, .compare), (.eraser, .delete)]
            for (i, item) in tools.enumerated() {
                iconButton(CGRect(x: 16 + CGFloat(i) * 40, y: y + 14, width: 34, height: 34), item.1, selected: tool == item.0)
            }
            for (i, entry) in PhotoExport.palette.enumerated() {
                let rect = CGRect(x: 270 + CGFloat(i) * 22, y: y + 22, width: 16, height: 16)
                entry.0.setFill()
                NSBezierPath(ovalIn: rect).fill()
                if i == swatch {
                    Palette.accent.setStroke()
                    NSBezierPath(ovalIn: rect.insetBy(dx: -3, dy: -3)).stroke()
                }
            }
        }
        iconButton(CGRect(x: bounds.width - 220, y: y + 14, width: 34, height: 34), .crop, selected: cropping)
        drawText(cropping ? "Crop" : "Draw", in: CGRect(x: bounds.width - 180, y: y + 14, width: 70, height: 34), size: 13, weight: .medium, color: Palette.soft)
    }

    var cropRatioLabel: String {
        switch cropRatio {
        case 1: return "1:1"
        case 4.0 / 3.0: return "4:3"
        case 3.0 / 2.0: return "3:2"
        case 16.0 / 9.0: return "16:9"
        default: return "Free"
        }
    }

    func drawTrimFooter(_ layout: OpLayout) {
        let track = CGRect(x: 36, y: CGFloat(layout.footer.y) + 13, width: bounds.width - 72, height: 44)
        Palette.raised.setFill()
        NSBezierPath(roundedRect: track, xRadius: 6, yRadius: 6).fill()
        let samples = 14
        let cell = track.width / CGFloat(samples)
        for i in 0..<samples {
            let slice = CGRect(x: track.minX + CGFloat(i) * cell, y: track.minY, width: cell, height: track.height)
            if trimFrames.indices.contains(i), let frame = trimFrames[i] { drawCG(frame, in: slice) }
        }
        let duration = max(player?.currentItem?.duration.seconds ?? trimEnd, 0.001)
        let x0 = track.minX + track.width * CGFloat(trimStart / duration)
        let x1 = track.minX + track.width * CGFloat(trimEnd / duration)
        NSColor(srgbRed: 0x0a/255, green: 0x0d/255, blue: 0x11/255, alpha: 0.81).setFill()
        CGRect(x: track.minX, y: track.minY, width: max(0, x0 - track.minX), height: track.height).fill()
        CGRect(x: x1, y: track.minY, width: max(0, track.maxX - x1), height: track.height).fill()
        Palette.accent.setFill()
        CGRect(x: x0, y: track.minY, width: max(2, x1 - x0), height: 2).fill()
        CGRect(x: x0, y: track.maxY - 2, width: max(2, x1 - x0), height: 2).fill()
        Palette.accent.setFill()
        NSBezierPath(roundedRect: CGRect(x: x0 - 9, y: track.minY, width: 18, height: track.height), xRadius: 5, yRadius: 5).fill()
        NSBezierPath(roundedRect: CGRect(x: x1 - 9, y: track.minY, width: 18, height: track.height), xRadius: 5, yRadius: 5).fill()
        drawText(String(format: "%.1f s – %.1f s", trimStart, trimEnd), in: CGRect(x: 36, y: track.maxY + 8, width: 220, height: 24), size: 13, weight: .medium, color: Palette.soft)
        if hasAudio {
            let box = keepAudioRect()
            if keepAudio {
                Palette.accent.setFill()
                NSBezierPath(roundedRect: CGRect(x: box.minX, y: box.midY - 7, width: 14, height: 14), xRadius: 3, yRadius: 3).fill()
                Icons.draw(.check, at: CGPoint(x: box.minX + 7, y: box.midY), size: 13, color: Palette.onAccent)
            } else {
                Palette.soft.setStroke()
                let outline = NSBezierPath(roundedRect: CGRect(x: box.minX, y: box.midY - 7, width: 14, height: 14), xRadius: 3, yRadius: 3)
                outline.lineWidth = 1.4
                outline.stroke()
            }
            drawText(bounds.width < 780 ? "Audio" : "Keep audio", in: CGRect(x: box.minX + 22, y: box.minY, width: box.width - 24, height: box.height), size: 13, weight: .medium, color: Palette.soft)
        }
    }

    func keepAudioRect() -> CGRect {
        CGRect(x: 142, y: bounds.height - 118 + 62, width: bounds.width < 780 ? 90 : 122, height: 34)
    }

    func drawHelp() {
        Palette.panel.setFill()
        let box = CGRect(x: bounds.midX - 220, y: bounds.midY - 150, width: 440, height: 300)
        NSBezierPath(roundedRect: box, xRadius: 12, yRadius: 12).fill()
        let lines = [
            "⌘O open    ⇧⌘O folder    ⌘V paste",
            "← → browse    G gallery    T filmstrip",
            "F fit    1 actual size    R rotate",
            "C compare    ⌘E edit or trim    A favorite",
            "Space play    ⌘← ⌘→ seek 5 s    V speed    ⇧V 1×",
            "Esc closes this help",
        ]
        for (i, line) in lines.enumerated() {
            drawText(line, in: CGRect(x: box.minX + 24, y: box.minY + 28 + CGFloat(i) * 36, width: box.width - 48, height: 28), size: 14, weight: .medium, color: Palette.ink)
        }
    }

    func noteBenchFrame() {
        guard image != nil, !benchWritten, let path = ProcessInfo.processInfo.environment["OPENPHOTOS_BENCH_OUT"] else { return }
        benchWritten = true
        let line = String(format: "%.3f\n", Date().timeIntervalSince1970 * 1000)
        try? line.write(toFile: path, atomically: true, encoding: .utf8)
        if ProcessInfo.processInfo.environment["OPENPHOTOS_BENCH_QUIT"] == "1" {
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.05) { NSApp.terminate(nil) }
        }
    }

    func imagePoint(from viewPoint: CGPoint) -> CGPoint? {
        let dest = CGRect(imageRect(layoutState()))
        guard dest.width > 0, dest.contains(viewPoint) else { return nil }
        let turned = view.turns % 2 == 1
        let width = turned ? imageSize.height : imageSize.width
        let height = turned ? imageSize.width : imageSize.height
        return CGPoint(
            x: (viewPoint.x - dest.minX) / dest.width * width,
            y: (viewPoint.y - dest.minY) / dest.height * height
        )
    }

    func handleEditorClick(_ p: CGPoint) -> Bool {
        if editing || trimming {
            if CGRect(x: 14, y: 9, width: 77, height: 34).contains(p) { requestLeave(nil); return true }
            if saveCopyRect().contains(p) { saveEdit(); return true }
        }
        if mode == .view && !editing && !trimming && CGRect(x: 109, y: 10, width: 82, height: 32).contains(p) {
            beginEdit()
            return true
        }
        guard editing else { return trimming && handleTrimClick(p) }
        let footerY = bounds.height - (cropping || bounds.width >= 1020 ? 62 : 103)
        if p.y >= footerY {
            if !cropping {
                let tools: [DrawTool] = [.pen, .marker, .arrow, .box, .oval, .eraser]
                for (i, item) in tools.enumerated() where CGRect(x: 16 + CGFloat(i) * 40, y: footerY + 14, width: 34, height: 34).contains(p) {
                    tool = item
                    cropping = false
                    needsDisplay = true
                    return true
                }
                for i in 0..<PhotoExport.palette.count where CGRect(x: 266 + CGFloat(i) * 22, y: footerY + 18, width: 24, height: 24).contains(p) {
                    swatch = i
                    needsDisplay = true
                    return true
                }
            }
            if p.x > bounds.width - 230 {
                cropping.toggle()
                needsDisplay = true
                return true
            }
            if cropping {
                let labels: [CGFloat?] = [nil, 1, 4.0 / 3.0, 3.0 / 2.0, 16.0 / 9.0]
                for (i, ratio) in labels.enumerated() where CGRect(x: 16 + CGFloat(i) * 52, y: footerY + 14, width: 48, height: 34).contains(p) {
                    cropRatio = ratio
                    applyCropRatio()
                    needsDisplay = true
                    return true
                }
            }
            return true
        }
        return false
    }

    func handleTrimClick(_ p: CGPoint) -> Bool {
        let footerY = bounds.height - 118
        guard p.y >= footerY else { return false }
        let track = CGRect(x: 36, y: footerY + 13, width: bounds.width - 72, height: 44)
        let duration = player?.currentItem?.duration.seconds ?? trimEnd
        if track.contains(p), duration > 0 {
            let startX = track.minX + track.width * CGFloat(trimStart / duration)
            let endX = track.minX + track.width * CGFloat(trimEnd / duration)
            if abs(p.x - startX) <= 12 || abs(p.x - endX) <= 12 {
                trimDrag = abs(p.x - startX) <= abs(p.x - endX) ? .start : .end
                updateTrimDrag(at: p)
            } else {
                let t = Double((p.x - track.minX) / track.width) * duration
                player?.seek(to: CMTime(seconds: t, preferredTimescale: 600), toleranceBefore: .zero, toleranceAfter: .zero)
                needsDisplay = true
            }
        }
        if hasAudio, keepAudioRect().contains(p) {
            keepAudio.toggle()
            needsDisplay = true
        }
        return true
    }

    func beginStroke(at p: CGPoint) {
        guard editing, !cropping, let point = imagePoint(from: p) else { return }
        if tool == .eraser {
            strokes.removeAll { stroke in stroke.points.contains { hypot($0.x - point.x, $0.y - point.y) < 18 } }
            needsDisplay = true
            return
        }
        activeStroke = Stroke(tool: tool, color: PhotoExport.palette[swatch].0, width: inkWidth, points: [point])
    }

    func continueStroke(at p: CGPoint) {
        guard activeStroke != nil, let point = imagePoint(from: p) else { return }
        if activeStroke?.tool == .pen || activeStroke?.tool == .marker {
            activeStroke?.points.append(point)
        } else if let first = activeStroke?.points.first {
            activeStroke?.points = [first, point]
        }
        needsDisplay = true
    }

    func endStroke() {
        if let activeStroke { strokes.append(activeStroke); redoStrokes = [] }
        activeStroke = nil
        needsDisplay = true
    }

    func finishSave() {
        let leave = pendingLeave
        pendingLeave = nil
        cancelEdit()
        leave?()
    }

    func saveEdit() {
        guard let source = editURL ?? current?.url else { return }
        guard !saving, !exporting else { return }
        let strokes = self.strokes
        let crop = cropSession ? self.crop : nil
        let turns = Int(view.turns)
        let start = trimStart
        let end = trimEnd
        let audio = keepAudio
        let trimmingNow = trimming
        let session = editSession
        let panel = NSSavePanel()
        panel.allowedContentTypes = trimmingNow ? [.mpeg4Movie] : [.jpeg, .png]
        panel.nameFieldStringValue = source.deletingPathExtension().lastPathComponent + (trimmingNow ? "-clip.mp4" : "-copy.jpg")
        panel.begin { [weak self] response in
            guard let self, response == .OK, let dest = panel.url else {
                self?.pendingLeave = nil
                return
            }
            guard self.editSession == session else { return }
            if trimmingNow {
                self.exporting = true
                PhotoExport.exportClip(source: source, start: start, end: end, keepAudio: audio, to: dest) { error in
                    DispatchQueue.main.async {
                        guard self.editSession == session else { return }
                        self.exporting = false
                        if let error, (error as NSError).code == 7 {
                            self.toast = "Export cancelled"
                            self.pendingLeave = nil
                        } else {
                            self.toast = error == nil ? "Saved clip" : "Couldn't save the clip"
                            if error == nil { self.finishSave() }
                            else { self.pendingLeave = nil }
                        }
                        self.needsDisplay = true
                    }
                }
            } else {
                self.saving = true
                DispatchQueue.global(qos: .userInitiated).async {
                    do {
                        try PhotoExport.saveCopy(source: source, turns: turns, crop: crop, strokes: strokes, to: dest)
                        DispatchQueue.main.async {
                            guard self.editSession == session else { return }
                            self.saving = false
                            self.toast = "Saved a copy"
                            self.finishSave()
                            self.needsDisplay = true
                        }
                    } catch {
                        DispatchQueue.main.async {
                            guard self.editSession == session else { return }
                            self.saving = false
                            self.pendingLeave = nil
                            self.toast = error.localizedDescription
                            self.needsDisplay = true
                        }
                    }
                }
            }
        }
    }

    func loadTrimFrames() {
        trimFrames = []
        guard let url = current?.url else { return }
        let duration = player?.currentItem?.duration.seconds ?? trimEnd
        guard duration.isFinite, duration > 0 else { return }
        DispatchQueue.global(qos: .userInitiated).async { [weak self] in
            let asset = AVURLAsset(url: url)
            let generator = AVAssetImageGenerator(asset: asset)
            generator.appliesPreferredTrackTransform = true
            generator.maximumSize = CGSize(width: 160, height: 88)
            var frames: [CGImage?] = Array(repeating: nil, count: 14)
            var last: CGImage?
            for i in 0..<14 {
                let t = duration * (Double(i) + 0.5) / 14
                if let image = try? generator.copyCGImage(at: CMTime(seconds: t, preferredTimescale: 600), actualTime: nil) {
                    frames[i] = image
                    last = image
                } else {
                    frames[i] = last
                }
            }
            DispatchQueue.main.async {
                guard let self, self.current?.url == url, self.trimming else { return }
                self.trimFrames = frames
                self.needsDisplay = true
            }
        }
    }

    func toggleCompare() {
        if compareItem != nil {
            compareItem = nil
            compareImage = nil
        } else if let current, !current.video {
            compareItem = current
            compareImage = image
        }
        needsDisplay = true
    }

    func toggleSlideshow() {
        if slideTimer != nil {
            slideTimer?.invalidate()
            slideTimer = nil
        } else if allowNavigation() {
            slideTimer = Timer.scheduledTimer(withTimeInterval: 5, repeats: true) { [weak self] _ in self?.step(1) }
        }
        needsDisplay = true
    }

    func pasteFromClipboard() {
        guard allowNavigation() else { return }
        let board = NSPasteboard.general
        if let url = board.readObjects(forClasses: [NSURL.self], options: nil)?.first as? URL {
            open(url: url)
            return
        }
        guard let image = NSImage(pasteboard: board), let tiff = image.tiffRepresentation, let rep = NSBitmapImageRep(data: tiff), let data = rep.representation(using: .png, properties: [:]) else { return }
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("OpenPhotos-paste-\(UUID().uuidString)", isDirectory: true)
        do {
            try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            let url = folder.appendingPathComponent("paste.png")
            try data.write(to: url, options: .atomic)
            if let pasteURL { try? FileManager.default.removeItem(at: pasteURL.deletingLastPathComponent()) }
            pasteURL = url
            openIsolated(url)
        } catch {
            toast = "Couldn't paste the image"
            needsDisplay = true
        }
    }

    func openIsolated(_ url: URL) {
        catalogGeneration += 1
        items = [MediaItem(url: url, video: false)]
        index = 0
        mode = .view
        showCurrent()
    }

    func rememberFavorite(_ path: String) {
        if favorites.contains(path) { favorites.remove(path) } else { favorites.insert(path) }
        if !PrivateStore.saveFavorites(favorites) {
            toast = "Couldn't update favorites"
        }
        needsDisplay = true
    }
}

enum CropDrag {
    case move(CGPoint)
    case resize(CGFloat, CGFloat)
}

enum TrimEdge { case start, end }

extension ViewerView {
    func applyCropRatio() {
        guard let ratio = cropRatio, imageSize.width > 0, imageSize.height > 0 else { return }
        let turned = view.turns % 2 == 1
        let imageAspect = (turned ? imageSize.height : imageSize.width) / (turned ? imageSize.width : imageSize.height)
        var width = crop.width
        var height = crop.height
        if width / max(height, 0.001) * imageAspect > ratio {
            width = height * ratio / imageAspect
        } else {
            height = width * imageAspect / ratio
        }
        width = min(max(width, 0.05), 1)
        height = min(max(height, 0.05), 1)
        let x = min(max(crop.midX - width / 2, 0), 1 - width)
        let y = min(max(crop.midY - height / 2, 0), 1 - height)
        crop = CGRect(x: x, y: y, width: width, height: height)
        cropSession = true
    }

    func beginCropDrag(at p: CGPoint) {
        guard var point = normalizedImagePoint(p) else { return }
        point.x = min(max(point.x, 0), 1)
        point.y = min(max(point.y, 0), 1)
        let handles: [(CGFloat, CGFloat)] = [(0, 0), (1, 0), (0, 1), (1, 1), (0.5, 0), (0.5, 1), (0, 0.5), (1, 0.5)]
        for handle in handles {
            let hx = crop.minX + crop.width * handle.0
            let hy = crop.minY + crop.height * handle.1
            if hypot(point.x - hx, point.y - hy) < 0.04 {
                cropDrag = .resize(handle.0, handle.1)
                return
            }
        }
        if crop.contains(point) { cropDrag = .move(point) }
    }

    func updateCropDrag(at p: CGPoint) {
        guard var point = normalizedImagePoint(p), let cropDrag else { return }
        point.x = min(max(point.x, 0), 1)
        point.y = min(max(point.y, 0), 1)
        switch cropDrag {
        case .move(let start):
            let dx = point.x - start.x
            let dy = point.y - start.y
            crop.origin.x = min(max(crop.origin.x + dx, 0), 1 - crop.width)
            crop.origin.y = min(max(crop.origin.y + dy, 0), 1 - crop.height)
            self.cropDrag = .move(point)
        case .resize(let hx, let hy):
            var rect = crop
            if hx == 0 { rect.origin.x = min(point.x, rect.maxX - 0.05); rect.size.width = crop.maxX - rect.origin.x }
            if hx == 1 { rect.size.width = max(0.05, min(point.x, 1) - rect.origin.x) }
            if hy == 0 { rect.origin.y = min(point.y, rect.maxY - 0.05); rect.size.height = crop.maxY - rect.origin.y }
            if hy == 1 { rect.size.height = max(0.05, min(point.y, 1) - rect.origin.y) }
            crop = rect.intersection(CGRect(x: 0, y: 0, width: 1, height: 1))
            if crop.isNull || crop.width < 0.05 || crop.height < 0.05 { crop = rect }
            if cropRatio != nil { applyCropRatio() }
        }
        cropSession = true
        needsDisplay = true
    }

    func normalizedImagePoint(_ p: CGPoint) -> CGPoint? {
        let dest = CGRect(imageRect(layoutState()))
        guard dest.width > 0, dest.height > 0 else { return nil }
        return CGPoint(x: (p.x - dest.minX) / dest.width, y: (p.y - dest.minY) / dest.height)
    }

    func beginTrimDrag(at p: CGPoint) -> Bool {
        let footerY = bounds.height - 118
        let track = CGRect(x: 36, y: footerY + 13, width: bounds.width - 72, height: 44)
        guard track.insetBy(dx: -12, dy: -8).contains(p) else { return false }
        let duration = max(player?.currentItem?.duration.seconds ?? trimEnd, 0.001)
        let startX = track.minX + track.width * CGFloat(trimStart / duration)
        let endX = track.minX + track.width * CGFloat(trimEnd / duration)
        guard abs(p.x - startX) <= 12 || abs(p.x - endX) <= 12 else { return false }
        trimDrag = abs(p.x - startX) <= abs(p.x - endX) ? .start : .end
        updateTrimDrag(at: p)
        return true
    }

    func updateTrimDrag(at p: CGPoint) {
        guard let trimDrag else { return }
        let track = CGRect(x: 36, y: bounds.height - 118 + 13, width: bounds.width - 72, height: 44)
        let duration = max(player?.currentItem?.duration.seconds ?? trimEnd, 0.001)
        let t = min(max(Double((p.x - track.minX) / track.width) * duration, 0), duration)
        if trimDrag == .start { trimStart = min(t, trimEnd - 0.1) }
        else { trimEnd = max(t, trimStart + 0.1) }
        player?.seek(to: CMTime(seconds: t, preferredTimescale: 600), toleranceBefore: CMTime(seconds: 0.12, preferredTimescale: 600), toleranceAfter: CMTime(seconds: 0.12, preferredTimescale: 600))
        needsDisplay = true
    }

    func previewTrim() {
        guard let player else { return }
        let now = player.currentTime().seconds
        if now < trimStart || now >= trimEnd - 0.05 {
            player.seek(to: CMTime(seconds: trimStart, preferredTimescale: 600))
        }
        if playing { player.pause(); playing = false }
        else { player.play(); playing = true }
        needsDisplay = true
    }

    func refreshTrimDuration() {
        DispatchQueue.global(qos: .userInitiated).async { [weak self] in
            guard let url = self?.current?.url else { return }
            let duration = AVURLAsset(url: url).duration.seconds
            DispatchQueue.main.async {
                guard let self, self.trimming, duration.isFinite, duration > 0 else { return }
                if self.trimEnd <= 0 { self.trimEnd = duration }
                self.needsDisplay = true
            }
        }
    }
}

extension CGImage {
    func drawFitting(in rect: CGRect) {
        let image = NSImage(cgImage: self, size: NSSize(width: width, height: height))
        let scale = min(rect.width / CGFloat(width), rect.height / CGFloat(height))
        let size = CGSize(width: CGFloat(width) * scale, height: CGFloat(height) * scale)
        image.draw(in: CGRect(x: rect.midX - size.width / 2, y: rect.midY - size.height / 2, width: size.width, height: size.height))
    }
}
