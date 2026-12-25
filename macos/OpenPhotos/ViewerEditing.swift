import AppKit
import AVFoundation

extension ViewerView {
    func beginEdit() {
        guard mode == .view, current != nil else { return }
        if current?.video == true {
            trimming = true
            editing = false
            let duration = player?.currentItem?.duration.seconds ?? 0
            trimStart = 0
            trimEnd = duration.isFinite ? duration : 0
            player?.pause()
            playing = false
        } else {
            editing = true
            trimming = false
            cropping = false
            strokes = []
            redoStrokes = []
            crop = CGRect(x: 0.08, y: 0.08, width: 0.84, height: 0.84)
        }
        needsDisplay = true
    }

    func cancelEdit() {
        editing = false
        trimming = false
        cropping = false
        activeStroke = nil
        needsDisplay = true
    }

    func drawStrokes(in dest: CGRect) {
        guard editing, imageSize.width > 0 else { return }
        guard let ctx = NSGraphicsContext.current?.cgContext else { return }
        ctx.saveGState()
        ctx.translateBy(x: dest.minX, y: dest.minY)
        ctx.scaleBy(x: dest.width / imageSize.width, y: dest.height / imageSize.height)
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
        let tools: [(DrawTool, Icon)] = [(.pen, .edit), (.marker, .edit), (.arrow, .next), (.box, .crop), (.oval, .compare), (.eraser, .delete)]
        for (i, item) in tools.enumerated() {
            iconButton(CGRect(x: 16 + CGFloat(i) * 40, y: y + 14, width: 34, height: 34), item.1, selected: tool == item.0 && !cropping)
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
        iconButton(CGRect(x: bounds.width - 220, y: y + 14, width: 34, height: 34), .crop, selected: cropping)
        drawText(cropping ? "Crop" : "Draw", in: CGRect(x: bounds.width - 180, y: y + 14, width: 70, height: 34), size: 13, weight: .medium, color: Palette.soft)
        if cropping {
            let labels = ["Free", "1:1", "4:3", "3:2", "16:9"]
            for (i, label) in labels.enumerated() {
                drawText(label, in: CGRect(x: 16 + CGFloat(i) * 52, y: y + 14, width: 48, height: 34), size: 12, weight: .medium, color: cropRatioLabel == label ? Palette.accent : Palette.soft, align: .center)
            }
        }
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
        let duration = max(trimEnd, 0.001)
        let x0 = track.minX + track.width * CGFloat(trimStart / max(player?.currentItem?.duration.seconds ?? duration, 0.001))
        let x1 = track.minX + track.width * CGFloat(trimEnd / max(player?.currentItem?.duration.seconds ?? duration, 0.001))
        Palette.accent.setFill()
        CGRect(x: x0, y: track.minY, width: max(2, x1 - x0), height: track.height).fill()
        drawText(String(format: "%.1f s – %.1f s", trimStart, trimEnd), in: CGRect(x: 36, y: track.maxY + 8, width: 220, height: 24), size: 13, weight: .medium, color: Palette.soft)
        drawText("Keep audio", in: CGRect(x: bounds.width - 160, y: track.maxY + 8, width: 120, height: 24), size: 13, weight: .medium, color: Palette.accent)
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
            "Space play    ⌘← ⌘→ seek 5 s    F5 slideshow",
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
        return CGPoint(
            x: (viewPoint.x - dest.minX) / dest.width * imageSize.width,
            y: (viewPoint.y - dest.minY) / dest.height * imageSize.height
        )
    }

    func handleEditorClick(_ p: CGPoint) -> Bool {
        if editing || trimming {
            if CGRect(x: 14, y: 9, width: 77, height: 34).contains(p) { cancelEdit(); return true }
            if CGRect(x: bounds.width - 250, y: 9, width: 120, height: 34).contains(p) { saveEdit(); return true }
        }
        if mode == .view && !editing && !trimming && CGRect(x: 109, y: 10, width: 82, height: 32).contains(p) {
            beginEdit()
            return true
        }
        guard editing else { return trimming && handleTrimClick(p) }
        let footerY = bounds.height - (cropping || bounds.width >= 1020 ? 62 : 103)
        if p.y >= footerY {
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
            if p.x > bounds.width - 230 { cropping.toggle(); needsDisplay = true; return true }
            if cropping {
                let labels: [CGFloat?] = [nil, 1, 4.0 / 3.0, 3.0 / 2.0, 16.0 / 9.0]
                for (i, ratio) in labels.enumerated() where CGRect(x: 16 + CGFloat(i) * 52, y: footerY + 14, width: 48, height: 34).contains(p) {
                    cropRatio = ratio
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
            let t = Double((p.x - track.minX) / track.width) * duration
            if abs(t - trimStart) < abs(t - trimEnd) { trimStart = min(t, trimEnd - 0.1) }
            else { trimEnd = max(t, trimStart + 0.1) }
            player?.seek(to: CMTime(seconds: t, preferredTimescale: 600))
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
        guard var stroke = activeStroke, let point = imagePoint(from: p) else { return }
        if stroke.tool == .pen || stroke.tool == .marker { stroke.points.append(point) }
        else { stroke.points = [stroke.points[0], point] }
        activeStroke = stroke
        needsDisplay = true
    }

    func endStroke() {
        if let activeStroke { strokes.append(activeStroke); redoStrokes = [] }
        activeStroke = nil
        needsDisplay = true
    }

    func saveEdit() {
        guard let source = current?.url else { return }
        let panel = NSSavePanel()
        panel.nameFieldStringValue = source.deletingPathExtension().lastPathComponent + (trimming ? "-clip.mp4" : "-copy.jpg")
        panel.begin { [weak self] response in
            guard let self, response == .OK, let dest = panel.url else { return }
            do {
                if self.trimming {
                    PhotoExport.exportClip(source: source, start: self.trimStart, end: self.trimEnd, keepAudio: true, to: dest) { error in
                        DispatchQueue.main.async {
                            self.toast = error == nil ? "Saved clip" : "Couldn't save the clip"
                            if error == nil { self.cancelEdit() }
                            self.needsDisplay = true
                        }
                    }
                } else {
                    try PhotoExport.saveCopy(source: source, turns: Int(self.view.turns), crop: self.cropping ? self.crop : nil, strokes: self.strokes, to: dest)
                    self.toast = "Saved a copy"
                    self.cancelEdit()
                }
            } catch {
                self.toast = error.localizedDescription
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
        } else {
            slideTimer = Timer.scheduledTimer(withTimeInterval: 4, repeats: true) { [weak self] _ in self?.step(1) }
        }
        needsDisplay = true
    }

    func pasteFromClipboard() {
        let board = NSPasteboard.general
        if let url = board.readObjects(forClasses: [NSURL.self], options: nil)?.first as? URL {
            open(url: url)
            return
        }
        guard let image = NSImage(pasteboard: board), let tiff = image.tiffRepresentation, let rep = NSBitmapImageRep(data: tiff), let data = rep.representation(using: .png, properties: [:]) else { return }
        let url = FileManager.default.temporaryDirectory.appendingPathComponent("OpenPhotos-paste.png")
        try? data.write(to: url)
        open(url: url)
    }

    func rememberFavorite(_ path: String) {
        if favorites.contains(path) { favorites.remove(path) } else { favorites.insert(path) }
        UserDefaults.standard.set(Array(favorites), forKey: "favorites")
        needsDisplay = true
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
