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
    static var testBeforePublish: (() -> Void)?
    private static var activeJob: ExportJob?
    private static var destinationsInFlight = Set<String>()

    final class ExportJob {
        let destination: URL
        let existed: Bool
        let identity: NSObject?
        var cancelled = false
        var session: AVAssetExportSession?

        init(destination: URL, existed: Bool, identity: NSObject?) {
            self.destination = destination
            self.existed = existed
            self.identity = identity
        }
    }

    static func saveCopy(source: URL, turns: Int, crop: CGRect?, strokes: [Stroke], to destination: URL) throws {
        try assertDistinctCopy(source: source, destination: destination)
        let job = try beginJob(destination: destination)
        defer { endJob(job) }
        let resolved = source.resolvingSymlinksInPath()
        guard let sourceSize = Media.imageSize(resolved) else {
            throw exportError(2, "Couldn't read the photo.")
        }
        let maxPixel = Int(max(sourceSize.width, sourceSize.height))
        guard let image = Media.thumbnail(url: resolved, maxPixel: max(maxPixel, 1)) else {
            throw exportError(2, "Couldn't read the photo.")
        }
        let composed = try compose(image, turns: turns, crop: crop, strokes: strokes)
        let scratch = try makeScratch(for: destination)
        defer { scratch.cleanup() }
        let ext = destination.pathExtension.lowercased()
        guard ext == "png" || ext == "jpg" || ext == "jpeg" else {
            throw exportError(12, "Save a copy as PNG or JPEG.")
        }
        let type = ext == "png" ? UTType.png.identifier : UTType.jpeg.identifier
        guard let dest = CGImageDestinationCreateWithURL(scratch.file as CFURL, type as CFString, 1, nil) else {
            throw exportError(3, "Couldn't create the copy.")
        }
        let options: [CFString: Any] = [kCGImageDestinationLossyCompressionQuality: 0.92]
        CGImageDestinationAddImage(dest, composed, options as CFDictionary)
        if !CGImageDestinationFinalize(dest) {
            throw exportError(4, "Couldn't write the copy.")
        }
        if testFailAfterTemporary {
            throw exportError(6, "The copy could not be finished.")
        }
        testBeforePublish?()
        try publish(scratch.file, to: destination, job: job)
    }

    static func exportClip(source: URL, start: Double, end: Double, keepAudio: Bool, to destination: URL, completion: @escaping (Error?) -> Void) {
        let job: ExportJob
        do {
            try assertDistinctCopy(source: source, destination: destination)
            job = try beginJob(destination: destination)
        } catch {
            completion(error)
            return
        }
        let scratch: Scratch
        do {
            scratch = try makeScratch(for: destination)
        } catch {
            endJob(job)
            completion(error)
            return
        }
        guard destination.pathExtension.lowercased() == "mp4" else {
            scratch.cleanup()
            endJob(job)
            completion(exportError(12, "Save the clip as MP4."))
            return
        }
        guard start.isFinite, end.isFinite, start >= 0, end > start, end - start >= 0.1 else {
            scratch.cleanup()
            endJob(job)
            completion(exportError(13, "Choose a valid trim range."))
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
            endJob(job)
            completion(error)
            return
        }
        guard let export = AVAssetExportSession(asset: composition, presetName: AVAssetExportPresetHighestQuality) else {
            scratch.cleanup()
            endJob(job)
            completion(exportError(5, "Couldn't start the export."))
            return
        }
        job.session = export
        activeJob = job
        export.outputURL = scratch.file
        export.outputFileType = .mp4
        if job.cancelled {
            export.cancelExport()
        }
        export.exportAsynchronously {
            let cancelled = job.cancelled || export.status == .cancelled
            let failure = export.error
            if self.activeJob === job { self.activeJob = nil }
            if cancelled {
                scratch.cleanup()
                self.endJob(job)
                completion(exportError(7, "The clip export was cancelled."))
                return
            }
            if let failure {
                scratch.cleanup()
                self.endJob(job)
                completion(failure)
                return
            }
            if testFailAfterTemporary {
                scratch.cleanup()
                self.endJob(job)
                completion(exportError(6, "The copy could not be finished."))
                return
            }
            do {
                self.testBeforePublish?()
                try self.publish(scratch.file, to: destination, job: job)
                scratch.cleanup()
                self.endJob(job)
                completion(nil)
            } catch {
                scratch.cleanup()
                self.endJob(job)
                completion(error)
            }
        }
    }

    static func cancelExport() {
        activeJob?.cancelled = true
        activeJob?.session?.cancelExport()
    }

    private static func beginJob(destination: URL) throws -> ExportJob {
        let key = destination.standardizedFileURL.path
        if destinationsInFlight.contains(key) {
            throw exportError(9, "That copy is already being saved.")
        }
        destinationsInFlight.insert(key)
        let resolved = destination.resolvingSymlinksInPath().standardizedFileURL
        let existed = FileManager.default.fileExists(atPath: resolved.path)
        let identity = existed ? (try? resolved.resourceValues(forKeys: [.fileResourceIdentifierKey]).fileResourceIdentifier) as? NSObject : nil
        return ExportJob(destination: destination, existed: existed, identity: identity)
    }

    private static func endJob(_ job: ExportJob) {
        destinationsInFlight.remove(job.destination.standardizedFileURL.path)
        if activeJob === job { activeJob = nil }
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

    private static func publish(_ temporary: URL, to destination: URL, job: ExportJob) throws {
        if job.cancelled {
            throw exportError(7, "The clip export was cancelled.")
        }
        let resolved = destination.resolvingSymlinksInPath().standardizedFileURL
        let exists = FileManager.default.fileExists(atPath: resolved.path)
        if job.existed {
            let current = (try? resolved.resourceValues(forKeys: [.fileResourceIdentifierKey]).fileResourceIdentifier) as? NSObject
            if !exists || current?.isEqual(job.identity) != true {
                throw exportError(10, "The destination changed while the copy was being saved.")
            }
            _ = try FileManager.default.replaceItemAt(resolved, withItemAt: temporary)
        } else if exists {
            throw exportError(10, "The destination changed while the copy was being saved.")
        } else {
            try FileManager.default.moveItem(at: temporary, to: destination.standardizedFileURL)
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

    private static func compose(_ image: CGImage, turns: Int, crop: CGRect?, strokes: [Stroke]) throws -> CGImage {
        let turns = ((turns % 4) + 4) % 4
        let swap = turns % 2 == 1
        let rotatedW = swap ? image.height : image.width
        let rotatedH = swap ? image.width : image.height
        let cropRect: CGRect
        if let crop {
            cropRect = CGRect(
                x: crop.minX * CGFloat(rotatedW),
                y: crop.minY * CGFloat(rotatedH),
                width: crop.width * CGFloat(rotatedW),
                height: crop.height * CGFloat(rotatedH)
            ).integral
        } else {
            cropRect = CGRect(x: 0, y: 0, width: rotatedW, height: rotatedH)
        }
        let width = max(Int(cropRect.width), 1)
        let height = max(Int(cropRect.height), 1)
        guard let ctx = CGContext(data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else {
            throw exportError(11, "Couldn't reserve memory for the copy.")
        }
        ctx.saveGState()
        ctx.translateBy(x: -cropRect.minX, y: -cropRect.minY)
        ctx.translateBy(x: CGFloat(rotatedW) / 2, y: CGFloat(rotatedH) / 2)
        ctx.rotate(by: CGFloat(turns) * .pi / 2)
        ctx.draw(image, in: CGRect(x: -CGFloat(image.width) / 2, y: -CGFloat(image.height) / 2, width: CGFloat(image.width), height: CGFloat(image.height)))
        ctx.restoreGState()
        if !strokes.isEmpty {
            ctx.saveGState()
            ctx.translateBy(x: -cropRect.minX, y: CGFloat(cropRect.maxY))
            ctx.scaleBy(x: 1, y: -1)
            for stroke in strokes { paint(stroke, in: ctx) }
            ctx.restoreGState()
        }
        guard let output = ctx.makeImage() else {
            throw exportError(11, "Couldn't reserve memory for the copy.")
        }
        return output
    }

    static func paint(_ stroke: Stroke, in ctx: CGContext) {
        guard let first = stroke.points.first, let last = stroke.points.last else { return }
        let marker = stroke.tool == .marker
        ctx.setStrokeColor(stroke.color.withAlphaComponent(marker ? 0.42 : 1).cgColor)
        ctx.setFillColor(stroke.color.withAlphaComponent(marker ? 0.42 : 1).cgColor)
        ctx.setLineWidth(marker ? stroke.width * 3 : stroke.width)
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
            let dx = last.x - first.x
            let dy = last.y - first.y
            let length = max(hypot(dx, dy), 0.001)
            let scale = min(stroke.width * 4.2 / length, 0.44)
            func wing(_ k: CGFloat) -> CGPoint {
                CGPoint(x: last.x - (dx + k * dy) * scale, y: last.y - (dy - k * dx) * scale)
            }
            ctx.beginPath()
            ctx.move(to: wing(0.62))
            ctx.addLine(to: last)
            ctx.addLine(to: wing(-0.62))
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
