import AppKit

struct ParityHit {
    let action: String
    let rect: CGRect
}

extension ViewerView {
    func parityControls() -> [ParityHit] {
        var hits: [ParityHit] = []
        func add(_ action: String, _ rect: CGRect) {
            hits.append(ParityHit(action: action, rect: rect))
        }
        if speedMenu {
            speedHits(add: add)
            return hits
        }
        if let popup {
            popupHits(popup, add: add)
            return hits
        }
        func button(_ action: String, x: CGFloat, cy: CGFloat) {
            add(action, CGRect(x: x, y: cy - 17, width: 34, height: 34))
        }
        let layout = layoutState()
        let w = bounds.width
        let h = bounds.height
        if mode == .home {
            let compact = h < 600
            let bottom: CGFloat = compact ? 56 : 82
            let area = CGRect(x: 0, y: 52, width: w, height: max(190, h - 52 - bottom))
            let x = min(max(w * 0.075, 34), 130)
            let paste = area.height >= 230
            let y = area.midY - (compact ? (paste ? 92 : 72) : (paste ? 114 : 91))
            let heading: CGFloat = w < 980 || compact ? 34 : 46
            let caption = y + heading + (compact ? 13 : 22)
            let actions = caption + (compact ? 41 : 58)
            let buttonH: CGFloat = compact ? 38 : 44
            add("Open", CGRect(x: x, y: actions, width: 154, height: buttonH))
            add("Folder", CGRect(x: x + 165, y: actions, width: 157, height: buttonH))
            if paste { add("Paste", CGRect(x: x, y: actions + buttonH + 16, width: 234, height: 32)) }
            let base = area.maxY
            let cy = base + bottom * 0.43
            if !paste {
                add("Paste", CGRect(x: x, y: cy - 16, width: 236, height: 32))
            } else {
                add("Favorites", CGRect(x: x, y: cy - 16, width: 218, height: 32))
            }
            if w > 610 {
                add("Help", CGRect(x: w - x - 134, y: cy - 16, width: 134, height: 32))
            }
        } else if mode == .grid {
            let small = w < 860
            let end = w - 26
            let header = 52 + 15
            add("Search", CGRect(x: end - (small ? 175 : 243), y: CGFloat(header), width: small ? 175 : 243, height: 35))
            let filtersY = CGFloat(52 + 74)
            var fx: CGFloat = 26
            for (action, width) in [("Filter(All)", CGFloat(42)), ("Filter(Photos)", 67), ("Filter(Videos)", 66), ("Filter(Stars)", 99)] {
                let star = action == "Filter(Stars)"
                _ = star
                add(action, CGRect(x: fx, y: filtersY - 15, width: width, height: 31))
                fx += width + 3
            }
            let cy = filtersY + (small ? 37 : 0)
            button("Tile(1)", x: end - 34, cy: cy)
            button("Tile(-1)", x: end - 70, cy: cy)
            add("Sort", CGRect(x: end - 215, y: cy - 16, width: 126, height: 32))
            let cols = max(1, Int(layout.cols))
            for i in items.indices {
                let col = i % cols
                let row = i / cols
                let cell = CGRect(
                    x: CGFloat(layout.grid_area.x) + CGFloat(col) * CGFloat(layout.cell),
                    y: CGFloat(layout.grid_area.y) + CGFloat(row) * CGFloat(layout.row) - galleryScroll,
                    width: CGFloat(layout.cell) - 12,
                    height: CGFloat(layout.row) - 12
                )
                let clip = CGRect(x: 0, y: CGFloat(layout.grid_area.y) - 4, width: w, height: CGFloat(layout.grid_area.h) + 5)
                let visible = cell.intersection(clip)
                if !visible.isNull && visible.width > 0 && visible.height > 0 {
                    add("Select(\(i))", visible)
                }
            }
            if CGFloat(layout.total) > CGFloat(layout.grid_area.h) {
                add("ScrollBar", CGRect(x: w - 17, y: CGFloat(layout.grid_area.y), width: 16, height: CGFloat(layout.grid_area.h)))
            }
        } else if mode == .view {
            let footer = CGRect(layout.footer)
            if trimming {
                let track = CGRect(x: 36, y: footer.minY + 13, width: w - 72, height: 44)
                add("Seek", track)
                let start = track.minX + track.width * 0.18
                let end = track.minX + track.width * 0.78
                add("TrimEdge(Start)", CGRect(x: start - 18, y: track.minY, width: 18, height: 44))
                add("TrimEdge(End)", CGRect(x: end, y: track.minY, width: 18, height: 44))
                let cy = footer.maxY - 29
                let wide = w >= 760
                let group: CGFloat = wide ? 213 : 161
                for (edge, left) in [("Start", CGFloat(14)), ("End", w - 14 - group)] {
                    add("Nudge(\(edge), -1)", CGRect(x: left, y: cy - 17, width: 34, height: 34))
                    add("Nudge(\(edge), 1)", CGRect(x: left + group - 34, y: cy - 17, width: 34, height: 34))
                    add("MarkEdge(\(edge))", CGRect(x: left + 36, y: cy - 17, width: group - 72, height: 34))
                }
                add("Play", CGRect(x: w / 2 - 58 - 20, y: cy - 20, width: 40, height: 40))
            } else if editing {
                editorHits(footer, add: add, button: button)
            } else if current?.video == true {
                videoHits(footer, layout: layout, add: add, button: button)
            } else {
                photoHits(footer, layout: layout, add: add, button: button)
            }
            if layout.strip.h > 0 {
                let pitch: CGFloat = 75
                let cap = max(1, Int((CGFloat(layout.strip.w) - 130) / pitch))
                let count = min(items.count, cap)
                let start = min(max(0, index - count / 2), max(0, items.count - count))
                let x = CGFloat(layout.strip.x + layout.strip.w / 2) - CGFloat(count) * pitch * 0.5
                let cy = CGFloat(layout.strip.y + layout.strip.h / 2)
                button("Step(-1)", x: x - 46, cy: cy)
                button("Step(1)", x: x + CGFloat(count) * pitch + 12, cy: cy)
                for i in start..<(start + count) {
                    let t = CGRect(x: (x + CGFloat(i - start) * pitch + 5).rounded(.down) - 3, y: cy - 28, width: 71, height: 56)
                    add("Select(\(i))", t)
                }
            }
        }
        headerHits(add: add, button: button)
        if speedMenu {
            hits.removeAll()
            speedHits(add: add)
        }
        if info, mode == .view, !editing, !trimming {
            let side = CGRect(layout.side)
            if side.width > 0 {
                hits.removeAll { $0.action == "Info" && $0.rect.minY < 52 }
                add("Info", CGRect(x: side.maxX - 45 - 17, y: side.minY + 31 - 17, width: 34, height: 34))
                add("Reveal", CGRect(x: side.minX + 21, y: side.maxY - 49, width: side.width - 42, height: 35))
            }
        }
        return hits
    }

    private func speedHits(add: (String, CGRect) -> Void) {
        let row: CGFloat = 33
        let h = row * 7 + 51
        let menu = CGRect(x: bounds.width - 254, y: max(8, bounds.height - 74 - h - 4), width: 196, height: h)
        for (i, rate) in [50, 75, 100, 125, 150, 175, 200].enumerated() {
            add("Rate(\(rate))", CGRect(x: menu.minX + 7, y: menu.minY + 43 + CGFloat(i) * row, width: menu.width - 14, height: row - 1))
        }
    }

    func parityAction(at point: CGPoint) -> String {
        for hit in parityControls().reversed() where hit.rect.contains(point) {
            return hit.action
        }
        return ""
    }

    private func headerHits(add: (String, CGRect) -> Void, button: (String, CGFloat, CGFloat) -> Void) {
        let w = bounds.width
        let cy: CGFloat = 26
        if mode == .home {
            // logo is not a hit target
        } else if !editing && !trimming {
            button("Home", 12, cy)
            button("Open", 51, cy)
            if mode == .view, compareItem == nil {
                add(current?.video == true ? "Trim" : "PhotoEdit", CGRect(x: 109, y: 10, width: 82, height: 32))
            }
        }
        var x = w
        add("Close", CGRect(x: x - 45, y: 0, width: 45, height: 51)); x -= 45
        add("Maximize", CGRect(x: x - 45, y: 0, width: 45, height: 51)); x -= 45
        add("Minimize", CGRect(x: x - 45, y: 0, width: 45, height: 51)); x -= 45
        x -= 8
        x -= 10
        if editing || trimming {
            let compact = w < 760
            let width: CGFloat = compact ? 112 : 143
            add("CancelEdit", CGRect(x: 14, y: cy - 17, width: 77, height: 34))
            if trimming {
                button("ResetTrim", 101, cy)
                add("KeepAudio", CGRect(x: 142, y: cy - 17, width: w < 760 ? 90 : 122, height: 34))
                add("SaveClip", CGRect(x: x - width, y: cy - 17, width: width, height: 34))
            } else {
                button("UndoEdit", 101, cy)
                button("Copy", 179, cy)
                add("Export", CGRect(x: x - width, y: cy - 17, width: width, height: 34))
            }
        } else if mode == .home {
            x -= 38
            button("Settings", x, cy)
            x -= 38
            button("Help", x, cy)
        } else {
            x -= 38
            button("More", x, cy)
            if mode == .view {
                x -= 38
                button("Info", x, cy)
                x -= 38
                button("Star", x, cy)
                if w >= 820 {
                    x -= 38
                    button("Trash", x, cy)
                }
            } else {
                x -= 38
                button("Favorites", x, cy)
                x -= 38
                button("Folder", x, cy)
            }
        }
    }

    private func photoHits(_ footer: CGRect, layout: OpLayout, add: (String, CGRect) -> Void, button: (String, CGFloat, CGFloat) -> Void) {
        let cy = footer.midY
        button("Grid", 14, cy)
        if items.count > 1 && bounds.height >= 500 { button("Strip", 54, cy) }
        let compact = footer.width < 780
        let labeled = footer.width >= 900
        let controls: CGFloat = compact ? 232 : (labeled ? 370 : 318)
        var x = (footer.midX - controls / 2).rounded()
        if imageSize.width > 0 {
            button("Zoom(-1)", x, cy)
            add("Actual", CGRect(x: x + 35, y: cy - 16, width: 69, height: 32))
            button("Zoom(1)", x + 105, cy)
            x += 146
            button("Fit", x, cy)
            add("Turn", CGRect(x: x + 53, y: cy - 17, width: labeled ? 86 : 34, height: 34))
            if labeled { x += 52 }
            if !compact {
                if compareItem == nil { button("Crop", x + 93, cy) }
                button("Compare", x + 133, cy)
            }
        }
        button("Slide", footer.width - 90, cy)
        button("Fullscreen", footer.width - 49, cy)
        _ = layout
    }

    private func videoHits(_ footer: CGRect, layout: OpLayout, add: (String, CGRect) -> Void, button: (String, CGFloat, CGFloat) -> Void) {
        let cy = footer.minY + 45
        add("Seek", CGRect(x: 22, y: footer.minY + 2, width: footer.width - 44, height: 20))
        var left: CGFloat = 13
        if footer.width >= 735 {
            button("Grid", 14, cy)
            left = 54
            if items.count > 1 && bounds.height >= 500 {
                button("Strip", 54, cy)
                left = 97
            }
            left += 6
            if footer.width > 765 && footer.width >= 1150 {
                left += 11 + 22 + textWidth("\(index + 1)  /  \(items.count)", size: 13)
            }
            left += 11
        }
        button("Mute", left, cy)
        left += 40
        let label = "0:00 / 0:00"
        let space = footer.midX - 88 - left
        let width = textWidth(label, size: 13) + 5
        if space - width >= 77 {
            let slider = min(space - width - 18, 88)
            add("Volume", CGRect(x: left, y: cy - 13, width: slider, height: 26))
        }
        let cx = footer.midX
        add("Skip(-10)", CGRect(x: cx - 75, y: cy - 20, width: 40, height: 40))
        add("Play", CGRect(x: cx - 20, y: cy - 20, width: 40, height: 40))
        add("Skip(10)", CGRect(x: cx + 35, y: cy - 20, width: 40, height: 40))
        button("Fullscreen", footer.width - 49, cy)
        add("Speed", CGRect(x: footer.width - 49 - 87, y: cy - 16, width: 74, height: 32))
        button("Loop", footer.width - 49 - 87 - 47, cy)
        _ = layout
    }

    private func editorHits(_ footer: CGRect, add: (String, CGRect) -> Void, button: (String, CGFloat, CGFloat) -> Void) {
        let split = footer.height > 80
        let cy = split ? footer.minY + 25 : footer.midY
        let narrow = footer.width < 680
        let tab: CGFloat = narrow ? 64 : 80
        add("Draw", CGRect(x: 14, y: cy - 17, width: tab - 3, height: 34))
        add("Crop", CGRect(x: 14 + tab, y: cy - 17, width: tab - 3, height: 34))
        var x: CGFloat = 14 + tab * 2 + 17
        let labeled = cropping || split ? footer.width >= 680 : footer.width >= 1100
        add("Turn", CGRect(x: x, y: cy - 17, width: labeled ? 86 : 34, height: 34))
        x += labeled ? 92 : 40
        if cropping {
            let unit = min(max((footer.width - x - 112) / 5, 43), 64)
            var pos = max(x, footer.midX - 2.5 * unit)
            for name in ["Ratio(Free)", "Ratio(Square)", "Ratio(Classic)", "Ratio(Print)", "Ratio(Wide)"] {
                add(name, CGRect(x: pos, y: cy - 16, width: unit - 2, height: 32))
                pos += unit
            }
            if cropRatio != nil && cropRatio != 1 {
                button("SwapRatio", pos + 4, cy)
            }
            button("ResetCrop", footer.width - 49, cy)
            return
        }
        let tools = ["Brush(Pen)", "Brush(Marker)", "Brush(Arrow)", "Brush(Box)", "Brush(Oval)", "Brush(Eraser)", "Brush(Pan)"]
        let spacing: CGFloat = split ? 40 : 38
        let group = CGFloat(tools.count) * spacing
        x = split ? footer.maxX - group - 13 : max(x + 19, footer.midX - (group + 224 + 151) / 2 + 48)
        for name in tools {
            button(name, x, cy)
            x += spacing
        }
        let swatchY = split ? footer.maxY - 27 : cy
        if split { x = 17 } else { x += 19 }
        for i in 0..<8 {
            add("Swatch(\(i))", CGRect(x: x, y: swatchY - 15, width: 28, height: 30))
            x += 28
        }
        x += 29
        add("InkWidth", CGRect(x: x, y: swatchY - 13, width: split ? min(max(footer.width - x - 160, 80), 146) : 91, height: 26))
        button("Fit", footer.width - 88, swatchY)
        if !strokes.isEmpty { button("ClearInk", footer.width - 49, swatchY) }
    }

    private func popupHits(_ popup: String, add: (String, CGRect) -> Void) {
        let w = bounds.width
        let h = bounds.height
        func panel(_ pw: CGFloat, _ ph: CGFloat) -> CGRect {
            let width = min(pw, w - 32)
            let height = min(ph, h - 28)
            return CGRect(x: (w / 2 - width / 2).rounded(), y: (h / 2 - height / 2).rounded(), width: width, height: height)
        }
        func dismiss(_ r: CGRect) {
            add("Dismiss", CGRect(x: r.maxX - 50, y: r.minY + 15, width: 34, height: 34))
        }
        if popup == "settings" {
            let r = panel(470, 465)
            dismiss(r)
            let x = r.minX + 23
            let width = r.width - 46
            let row = min((r.height - 137) / 6, 51)
            var y = r.minY + 59
            for action in ["History", "Strip", "Wheel", "Loop", "Backdrop"] {
                add(action, CGRect(x: x, y: y, width: width, height: row))
                y += row
            }
            add("Interval(-1)", CGRect(x: x + width - 123, y: y + row / 2 - 17, width: 34, height: 34))
            add("Interval(1)", CGRect(x: x + width - 34, y: y + row / 2 - 17, width: 34, height: 34))
            let half = (width - 10) / 2
            add("Defaults", CGRect(x: x, y: r.maxY - 58, width: half, height: 36))
            add("Privacy", CGRect(x: x + half + 10, y: r.maxY - 58, width: half, height: 36))
            return
        }
        if popup == "help" {
            let r = panel(782, 82 + 14 * 34)
            dismiss(r)
            return
        }
        if popup == "discard" {
            let r = panel(446, 209)
            dismiss(r)
            add("Dismiss", CGRect(x: r.maxX - 264, y: r.maxY - 58, width: 105, height: 36))
            add("Confirm", CGRect(x: r.maxX - 148, y: r.maxY - 58, width: 124, height: 36))
            return
        }
        if popup == "sort" || popup == "more" || popup == "more-video" {
            let entries: [String]
            if popup == "sort" {
                entries = ["Order(Name)", "Order(New)", "Order(Size)", "Order(Kind)", "Reverse"]
            } else if current?.video == true {
                entries = ["Open", "Folder", "Paste", "Favorites", "Copy", "Export", "Trim", "Backdrop", "CopyPath", "Rename", "Reveal", "OpenWith", "Trash", "Slide", "Settings", "Help"]
            } else {
                entries = ["Open", "Folder", "Paste", "Favorites", "Copy", "Export", "PhotoEdit", "Crop", "Compare", "Backdrop", "CopyPath", "Rename", "Reveal", "OpenWith", "Wallpaper", "Trash", "Slide", "Settings", "Help"]
            }
            let row: CGFloat = 34
            let maxRows = max(Int(((h - 32) / row).rounded(.down)), 1)
            let cols = Int(ceil(Double(entries.count) / Double(maxRows)))
            let rows = Int(ceil(Double(entries.count) / Double(cols)))
            let menuW = popup == "sort" ? 198 : min(CGFloat(cols) * 302, w - 20)
            let menuH = CGFloat(rows) * row + 14
            let anchor = popup == "sort" ? CGPoint(x: w - 26 - 215 + 63, y: 52 + 74) : CGPoint(x: w - 45 - 45 - 45 - 8 - 10 - 38 + 17, y: 26)
            let x = anchor.x > w / 2 ? anchor.x - menuW + 22 : anchor.x - 8
            let origin = CGPoint(x: min(max(x, 9), max(w - menuW - 9, 9)), y: min(max(anchor.y, 9), max(h - menuH - 9, 9)))
            let cw = (menuW - 12) / CGFloat(cols)
            for (i, action) in entries.enumerated() {
                add(action, CGRect(x: origin.x + 6 + CGFloat(i / rows) * cw, y: origin.y + 7 + CGFloat(i % rows) * row, width: cw, height: row))
            }
        }
    }

    private func textWidth(_ text: String, size: CGFloat) -> CGFloat {
        (text as NSString).size(withAttributes: [.font: NSFont.systemFont(ofSize: size, weight: .medium)]).width.rounded(.up)
    }
}
