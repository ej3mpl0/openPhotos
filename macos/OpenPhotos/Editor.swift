import AppKit
import AVFoundation
import ImageIO
import UniformTypeIdentifiers

enum DrawTool: String {
    case pen, marker, arrow, box, oval, eraser
}

struct Stroke {
    var tool: DrawTool
    var color: NSColor
    var width: CGFloat
    var points: [CGPoint]
}

enum PhotoExport {
    static let palette: [(NSColor, String)] = [
        (NSColor(srgbRed: 1, green: 0x5d/255, blue: 0x5d/255, alpha: 1), "Red"),
        (NSColor(srgbRed: 1, green: 0x9b/255, blue: 0x48/255, alpha: 1), "Orange"),
        (NSColor(srgbRed: 1, green: 0xdc/255, blue: 0x50/255, alpha: 1), "Yellow"),
        (NSColor(srgbRed: 0x4b/255, green: 0xdd/255, blue: 0xab/255, alpha: 1), "Green"),
        (NSColor(srgbRed: 0x47/255, green: 0x9c/255, blue: 1, alpha: 1), "Blue"),
        (NSColor(srgbRed: 0xb1/255, green: 0x87/255, blue: 1, alpha: 1), "Purple"),
        (.white, "White"),
        (NSColor(srgbRed: 0x12/255, green: 0x14/255, blue: 0x17/255, alpha: 1), "Black"),
    ]

    static func saveCopy(source: URL, turns: Int, crop: CGRect?, strokes: [Stroke], to destination: URL) throws {
        let source = source.resolvingSymlinksInPath().standardizedFileURL
        let destination = destination.resolvingSymlinksInPath().standardizedFileURL
        guard source != destination else {
            throw NSError(domain: "OpenPhotos", code: 1, userInfo: [NSLocalizedDescriptionKey: "Save a copy cannot replace the original."])
        }
        guard let image = Media.thumbnail(url: source, maxPixel: 20000) else {
            throw NSError(domain: "OpenPhotos", code: 2, userInfo: [NSLocalizedDescriptionKey: "Couldn't read the photo."])
        }
        let rotated = rotate(image, turns: turns)
        let drawn = draw(strokes, on: rotated)
        let cropped = cropImage(drawn, crop: crop)
        let folder = destination.deletingLastPathComponent()
        let temporary = folder.appendingPathComponent(".\(destination.lastPathComponent).partial")
        try? FileManager.default.removeItem(at: temporary)
        let type = destination.pathExtension.lowercased() == "png" ? UTType.png.identifier : UTType.jpeg.identifier
        guard let dest = CGImageDestinationCreateWithURL(temporary as CFURL, type as CFString, 1, nil) else {
            throw NSError(domain: "OpenPhotos", code: 3, userInfo: [NSLocalizedDescriptionKey: "Couldn't create the copy."])
        }
        let options: [CFString: Any] = [kCGImageDestinationLossyCompressionQuality: 0.92]
        CGImageDestinationAddImage(dest, cropped, options as CFDictionary)
        if !CGImageDestinationFinalize(dest) {
            try? FileManager.default.removeItem(at: temporary)
            throw NSError(domain: "OpenPhotos", code: 4, userInfo: [NSLocalizedDescriptionKey: "Couldn't write the copy."])
        }
        do {
            if FileManager.default.fileExists(atPath: destination.path) {
                _ = try FileManager.default.replaceItemAt(destination, withItemAt: temporary)
            } else {
                try FileManager.default.moveItem(at: temporary, to: destination)
            }
        } catch {
            try? FileManager.default.removeItem(at: temporary)
            throw error
        }
    }

    static func exportClip(source: URL, start: Double, end: Double, keepAudio: Bool, to destination: URL, completion: @escaping (Error?) -> Void) {
        let asset = AVURLAsset(url: source)
        let composition = AVMutableComposition()
        let range = CMTimeRange(start: CMTime(seconds: start, preferredTimescale: 600), end: CMTime(seconds: end, preferredTimescale: 600))
        do {
            if let video = asset.tracks(withMediaType: .video).first {
                let track = composition.addMutableTrack(withMediaType: .video, preferredTrackID: kCMPersistentTrackID_Invalid)
                try track?.insertTimeRange(range, of: video, at: .zero)
                track?.preferredTransform = video.preferredTransform
            }
            if keepAudio, let audio = asset.tracks(withMediaType: .audio).first {
                let track = composition.addMutableTrack(withMediaType: .audio, preferredTrackID: kCMPersistentTrackID_Invalid)
                try track?.insertTimeRange(range, of: audio, at: .zero)
            }
        } catch {
            completion(error)
            return
        }
        guard let export = AVAssetExportSession(asset: composition, presetName: AVAssetExportPresetHighestQuality) else {
            completion(NSError(domain: "OpenPhotos", code: 5, userInfo: [NSLocalizedDescriptionKey: "Couldn't start the export."]))
            return
        }
        export.outputURL = destination
        export.outputFileType = .mp4
        export.exportAsynchronously { completion(export.error) }
    }

    private static func rotate(_ image: CGImage, turns: Int) -> CGImage {
        let turns = ((turns % 4) + 4) % 4
        if turns == 0 { return image }
        let swap = turns % 2 == 1
        let width = swap ? image.height : image.width
        let height = swap ? image.width : image.height
        guard let ctx = CGContext(data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return image }
        ctx.translateBy(x: CGFloat(width) / 2, y: CGFloat(height) / 2)
        ctx.rotate(by: CGFloat(turns) * .pi / 2)
        ctx.draw(image, in: CGRect(x: -CGFloat(image.width) / 2, y: -CGFloat(image.height) / 2, width: CGFloat(image.width), height: CGFloat(image.height)))
        return ctx.makeImage() ?? image
    }

    private static func draw(_ strokes: [Stroke], on image: CGImage) -> CGImage {
        guard !strokes.isEmpty else { return image }
        let width = image.width
        let height = image.height
        guard let ctx = CGContext(data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return image }
        ctx.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
        ctx.translateBy(x: 0, y: CGFloat(height))
        ctx.scaleBy(x: 1, y: -1)
        for stroke in strokes { paint(stroke, in: ctx) }
        return ctx.makeImage() ?? image
    }

    static func paint(_ stroke: Stroke, in ctx: CGContext) {
        guard let first = stroke.points.first, let last = stroke.points.last else { return }
        ctx.setStrokeColor(stroke.color.cgColor)
        ctx.setFillColor(stroke.color.withAlphaComponent(stroke.tool == .marker ? 0.35 : 1).cgColor)
        ctx.setLineWidth(stroke.tool == .marker ? stroke.width * 2.2 : stroke.width)
        ctx.setLineCap(.round)
        ctx.setLineJoin(.round)
        switch stroke.tool {
        case .pen, .marker, .eraser:
            ctx.beginPath()
            ctx.move(to: first)
            for point in stroke.points.dropFirst() { ctx.addLine(to: point) }
            ctx.strokePath()
        case .arrow:
            ctx.beginPath()
            ctx.move(to: first)
            ctx.addLine(to: last)
            ctx.strokePath()
        case .box:
            ctx.stroke(CGRect(x: min(first.x, last.x), y: min(first.y, last.y), width: abs(last.x - first.x), height: abs(last.y - first.y)))
        case .oval:
            ctx.strokeEllipse(in: CGRect(x: min(first.x, last.x), y: min(first.y, last.y), width: abs(last.x - first.x), height: abs(last.y - first.y)))
        }
    }

    private static func cropImage(_ image: CGImage, crop: CGRect?) -> CGImage {
        guard let crop else { return image }
        let rect = CGRect(
            x: crop.minX * CGFloat(image.width),
            y: crop.minY * CGFloat(image.height),
            width: crop.width * CGFloat(image.width),
            height: crop.height * CGFloat(image.height)
        ).integral
        return image.cropping(to: rect) ?? image
    }
}
