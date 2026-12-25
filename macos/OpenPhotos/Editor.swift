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

    static var testFailAfterTemporary = false
    private static var activeExport: AVAssetExportSession?
    private static var exportCancelled = false

    static func saveCopy(source: URL, turns: Int, crop: CGRect?, strokes: [Stroke], to destination: URL) throws {
        try assertDistinctCopy(source: source, destination: destination)
        guard let image = Media.thumbnail(url: source.resolvingSymlinksInPath(), maxPixel: 20000) else {
            throw exportError(2, "Couldn't read the photo.")
        }
        let rotated = rotate(image, turns: turns)
        let drawn = draw(strokes, on: rotated)
        let cropped = cropImage(drawn, crop: crop)
        let scratch = try makeScratch(for: destination)
        defer { scratch.cleanup() }
        let type = destination.pathExtension.lowercased() == "png" ? UTType.png.identifier : UTType.jpeg.identifier
        guard let dest = CGImageDestinationCreateWithURL(scratch.file as CFURL, type as CFString, 1, nil) else {
            throw exportError(3, "Couldn't create the copy.")
        }
        let options: [CFString: Any] = [kCGImageDestinationLossyCompressionQuality: 0.92]
        CGImageDestinationAddImage(dest, cropped, options as CFDictionary)
        if !CGImageDestinationFinalize(dest) {
            throw exportError(4, "Couldn't write the copy.")
        }
        if testFailAfterTemporary {
            throw exportError(6, "The copy could not be finished.")
        }
        try publish(scratch.file, to: destination)
    }

    static func exportClip(source: URL, start: Double, end: Double, keepAudio: Bool, to destination: URL, completion: @escaping (Error?) -> Void) {
        exportCancelled = false
        do {
            try assertDistinctCopy(source: source, destination: destination)
        } catch {
            completion(error)
            return
        }
        let scratch: Scratch
        do {
            scratch = try makeScratch(for: destination)
        } catch {
            completion(error)
            return
        }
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
            scratch.cleanup()
            completion(error)
            return
        }
        guard let export = AVAssetExportSession(asset: composition, presetName: AVAssetExportPresetHighestQuality) else {
            scratch.cleanup()
            completion(exportError(5, "Couldn't start the export."))
            return
        }
        activeExport = export
        export.outputURL = scratch.file
        export.outputFileType = .mp4
        if exportCancelled {
            export.cancelExport()
        }
        export.exportAsynchronously {
            let cancelled = exportCancelled || export.status == .cancelled
            let failure = export.error
            activeExport = nil
            if cancelled {
                scratch.cleanup()
                completion(exportError(7, "The clip export was cancelled."))
                return
            }
            if let failure {
                scratch.cleanup()
                completion(failure)
                return
            }
            if testFailAfterTemporary {
                scratch.cleanup()
                completion(exportError(6, "The copy could not be finished."))
                return
            }
            do {
                try publish(scratch.file, to: destination)
                scratch.cleanup()
                completion(nil)
            } catch {
                scratch.cleanup()
                completion(error)
            }
        }
    }

    static func cancelExport() {
        exportCancelled = true
        activeExport?.cancelExport()
    }

    static func hasAudio(_ url: URL) -> Bool {
        !AVURLAsset(url: url).tracks(withMediaType: .audio).isEmpty
    }

    static func audioTrackCount(_ url: URL) -> Int {
        AVURLAsset(url: url).tracks(withMediaType: .audio).count
    }

    private struct Scratch {
        let directory: URL
        let file: URL
        func cleanup() {
            try? FileManager.default.removeItem(at: directory)
        }
    }

    private static func makeScratch(for destination: URL) throws -> Scratch {
        let directory = try FileManager.default.url(
            for: .itemReplacementDirectory,
            in: .userDomainMask,
            appropriateFor: destination,
            create: true
        )
        let ext = destination.pathExtension.isEmpty ? "tmp" : destination.pathExtension
        let file = directory.appendingPathComponent("export-\(UUID().uuidString).\(ext)")
        return Scratch(directory: directory, file: file)
    }

    private static func publish(_ temporary: URL, to destination: URL) throws {
        let destination = destination.resolvingSymlinksInPath().standardizedFileURL
        if FileManager.default.fileExists(atPath: destination.path) {
            _ = try FileManager.default.replaceItemAt(destination, withItemAt: temporary)
        } else {
            try FileManager.default.moveItem(at: temporary, to: destination)
        }
    }

    private static func assertDistinctCopy(source: URL, destination: URL) throws {
        if sameFile(source, destination) {
            throw exportError(1, "Save a copy cannot replace the original.")
        }
        let folder = destination.deletingLastPathComponent()
        var isDirectory: ObjCBool = false
        guard FileManager.default.fileExists(atPath: folder.path, isDirectory: &isDirectory), isDirectory.boolValue else {
            throw exportError(8, "Couldn't create the copy.")
        }
    }

    static func sameFile(_ a: URL, _ b: URL) -> Bool {
        let left = a.resolvingSymlinksInPath().standardizedFileURL
        let right = b.resolvingSymlinksInPath().standardizedFileURL
        if left.path == right.path { return true }
        let keys: Set<URLResourceKey> = [.fileResourceIdentifierKey]
        guard FileManager.default.fileExists(atPath: left.path),
              FileManager.default.fileExists(atPath: right.path),
              let idA = try? left.resourceValues(forKeys: keys).fileResourceIdentifier,
              let idB = try? right.resourceValues(forKeys: keys).fileResourceIdentifier else { return false }
        return idA.isEqual(idB)
    }

    private static func exportError(_ code: Int, _ message: String) -> NSError {
        NSError(domain: "OpenPhotos", code: code, userInfo: [NSLocalizedDescriptionKey: message])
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
