import AppKit

@main
struct MacParity {
    static func main() {
        let out = URL(fileURLWithPath: CommandLine.arguments.dropFirst().first ?? "/tmp/openphotos-parity")
        try? FileManager.default.createDirectory(at: out, withIntermediateDirectories: true)
        let controls = out.appendingPathComponent("controls.tsv")
        let regions = out.appendingPathComponent("regions.tsv")
        try? "state\twidth\theight\tscale\tpx_w\tpx_h\tz\taction\tx\ty\tw\th\tcenter_action\n".write(to: controls, atomically: true, encoding: .utf8)
        try? "state\twidth\theight\tscale\tpx_w\tpx_h\tregion\tx\ty\tw\th\n".write(to: regions, atomically: true, encoding: .utf8)

        let app = NSApplication.shared
        app.setActivationPolicy(.accessory)
        let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 1260, height: 840), styleMask: [.titled, .resizable, .fullSizeContentView], backing: .buffered, defer: false)
        let viewer = ViewerView(frame: NSRect(x: 0, y: 0, width: 1260, height: 840))
        window.contentView = viewer
        window.orderFront(nil)

        let samples = URL(fileURLWithPath: "docs/qa/macos/referencia/Samples")
        let cases: [(Int, Int, Double, Int, Int)] = [
            (550, 385, 1, 550, 385),
            (679, 433, 1.25, 848, 541),
            (680, 445, 1, 680, 445),
            (734, 501, 1, 734, 501),
            (735, 520, 1.5, 1102, 780),
            (760, 500, 1, 760, 500),
            (780, 585, 1, 780, 585),
            (800, 480, 2, 1600, 960),
            (820, 600, 1.25, 1025, 750),
            (899, 600, 1, 899, 600),
            (900, 600, 1, 900, 600),
            (1019, 640, 1, 1019, 640),
            (1020, 640, 1, 1020, 640),
            (1040, 720, 1, 1040, 720),
            (1099, 720, 1, 1099, 720),
            (1100, 720, 1, 1100, 720),
            (1150, 700, 1.5, 1725, 1050),
            (1260, 840, 1, 1260, 840),
            (1920, 1080, 1, 1920, 1080),
        ]

        let states = ["06-home", "07-settings", "08-shortcuts", "01-viewer", "12-more", "17-info", "15-photo-clean", "11-draw", "04-crop", "14-discard", "02-gallery", "13-sort", "03-compare", "05-video", "18-more-video", "16-video-clean", "10-trim", "09-speed"]
        for state in states {
            apply(state, viewer: viewer, samples: samples)
            for item in cases {
                let width = item.0, height = item.1, scale = item.2, pxW = item.3, pxH = item.4
                let logicalW = Double(pxW) / scale
                let logicalH = Double(pxH) / scale
                window.setContentSize(NSSize(width: logicalW, height: logicalH))
                viewer.frame = NSRect(x: 0, y: 0, width: logicalW, height: logicalH)
                viewer.layoutSubtreeIfNeeded()
                dump(state: state, width: width, height: height, scale: scale, pxW: pxW, pxH: pxH, viewer: viewer, controls: controls, regions: regions)
            }
        }
        print("wrote \(out.path)")
    }

    static func apply(_ state: String, viewer: ViewerView, samples: URL) {
        viewer.editing = false
        viewer.trimming = false
        viewer.cropping = false
        viewer.compareItem = nil
        viewer.speedMenu = false
        viewer.strip = true
        viewer.info = false
        viewer.popup = nil
        if state == "07-settings" { viewer.mode = .home; viewer.popup = "settings"; return }
        if state == "08-shortcuts" { viewer.mode = .home; viewer.popup = "help"; return }
        if state == "12-more" { openFolder(viewer, samples); viewer.popup = "more"; return }
        if state == "18-more-video" {
            openFolder(viewer, samples)
            if let index = viewer.items.firstIndex(where: { $0.video }) { viewer.index = index }
            viewer.popup = "more-video"
            return
        }
        if state == "13-sort" { openFolder(viewer, samples); viewer.mode = .grid; viewer.popup = "sort"; return }
        if state == "14-discard" { openFolder(viewer, samples); viewer.beginEdit(); viewer.popup = "discard"; return }
        if state == "17-info" { openFolder(viewer, samples); viewer.info = true; return }
        switch state {
        case "06-home":
            viewer.mode = .home
            viewer.items = []
        case "02-gallery":
            openFolder(viewer, samples)
            viewer.mode = .grid
        case "05-video", "16-video-clean", "09-speed", "10-trim":
            openFolder(viewer, samples)
            if let index = viewer.items.firstIndex(where: { $0.video }) {
                viewer.index = index
                viewer.mode = .view
                viewer.showCurrent()
            }
            if state == "16-video-clean" || state == "09-speed" { viewer.strip = false }
            if state == "09-speed" { viewer.speed = 1.5; viewer.speedMenu = true; viewer.popup = nil }
            if state == "10-trim" { viewer.beginEdit() }
        default:
            openFolder(viewer, samples)
            viewer.mode = .view
            viewer.index = 0
            viewer.showCurrent()
            if state == "15-photo-clean" { viewer.strip = false }
            if state == "03-compare" { viewer.toggleCompare() }
            if state == "11-draw" { viewer.beginEdit() }
            if state == "04-crop" {
                if viewer.items.count > 2 { viewer.index = 2; viewer.showCurrent() }
                viewer.beginEdit()
                viewer.cropping = true
                viewer.cropRatio = 16.0 / 9.0
            }
            if state == "11-draw" {
                viewer.strokes = [Stroke(tool: .pen, color: .red, width: 4, points: [CGPoint(x: 10, y: 10), CGPoint(x: 40, y: 40)])]
            }
        }
    }

    static func openFolder(_ viewer: ViewerView, _ samples: URL) {
        let files = ((try? FileManager.default.contentsOfDirectory(at: samples, includingPropertiesForKeys: nil)) ?? [])
            .filter { Media.kind(of: $0) != nil }
            .sorted { $0.lastPathComponent.localizedStandardCompare($1.lastPathComponent) == .orderedAscending }
        viewer.items = files.map { MediaItem(url: $0, video: Media.kind(of: $0) == .video) }
        viewer.index = 0
        viewer.mode = .view
        if let image = viewer.items.first, !image.video, let size = Media.imageSize(image.url) {
            viewer.imageSize = size
        }
    }

    static func dump(state: String, width: Int, height: Int, scale: Double, pxW: Int, pxH: Int, viewer: ViewerView, controls: URL, regions: URL) {
        let id = "\(state)\t\(width)\t\(height)\t\(scale == floor(scale) ? String(Int(scale)) : String(scale))\t\(pxW)\t\(pxH)"
        var controlText = (try? String(contentsOf: controls, encoding: .utf8)) ?? ""
        for (z, hit) in viewer.parityControls().enumerated() {
            let center = CGPoint(x: hit.rect.midX, y: hit.rect.midY)
            let actual = viewer.parityAction(at: center)
            controlText += String(format: "%@\t%d\t%@\t%.4f\t%.4f\t%.4f\t%.4f\t%@\n", id, z, hit.action, hit.rect.minX, hit.rect.minY, hit.rect.width, hit.rect.height, actual)
        }
        try? controlText.write(to: controls, atomically: true, encoding: .utf8)
        let layout = viewer.layoutState()
        var regionText = (try? String(contentsOf: regions, encoding: .utf8)) ?? ""
        let rows: [(String, OpRect)] = [
            ("screen", layout.screen), ("top", layout.top), ("stage", layout.stage), ("image", layout.image),
            ("pinned", layout.pinned), ("footer", layout.footer), ("strip", layout.strip), ("side", layout.side), ("grid", layout.grid_area),
        ]
        for (name, rect) in rows {
            regionText += String(format: "%@\t%@\t%.4f\t%.4f\t%.4f\t%.4f\n", id, name, rect.x, rect.y, rect.w, rect.h)
        }
        try? regionText.write(to: regions, atomically: true, encoding: .utf8)
    }
}
