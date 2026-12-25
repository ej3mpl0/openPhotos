import AppKit
import AVFoundation
import ImageIO

enum MediaKind {
    case photo, video
}

struct MediaItem: Equatable {
    let url: URL
    let video: Bool
    var name: String { url.lastPathComponent }
}

enum Media {
    static let photos: Set<String> = ["jpg", "jpeg", "jpe", "jfif", "png", "apng", "bmp", "gif", "tif", "tiff", "webp", "heic", "heif", "avif", "ico", "svg"]
    static let videos: Set<String> = ["mp4", "m4v", "mov", "avi", "mkv", "webm", "mpg", "mpeg", "3gp"]

    static func kind(of url: URL) -> MediaKind? {
        let ext = url.pathExtension.lowercased()
        if videos.contains(ext) { return .video }
        if photos.contains(ext) { return .photo }
        return nil
    }

    static func scan(folder: URL) -> [MediaItem] {
        let urls = (try? FileManager.default.contentsOfDirectory(at: folder, includingPropertiesForKeys: nil, options: [.skipsHiddenFiles])) ?? []
        return urls.compactMap { url in
            guard let kind = kind(of: url) else { return nil }
            return MediaItem(url: url.resolvingSymlinksInPath().standardizedFileURL, video: kind == .video)
        }
        .sorted { $0.name.localizedStandardCompare($1.name) == .orderedAscending }
    }

    static func imageSize(_ url: URL) -> CGSize? {
        guard let source = CGImageSourceCreateWithURL(url as CFURL, nil),
              let props = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any] else { return nil }
        let w = (props[kCGImagePropertyPixelWidth] as? NSNumber)?.doubleValue ?? 0
        let h = (props[kCGImagePropertyPixelHeight] as? NSNumber)?.doubleValue ?? 0
        let orientation = (props[kCGImagePropertyOrientation] as? NSNumber)?.intValue ?? 1
        if [5, 6, 7, 8].contains(orientation) { return CGSize(width: h, height: w) }
        return CGSize(width: w, height: h)
    }

    static func thumbnail(url: URL, maxPixel: Int) -> CGImage? {
        guard let source = CGImageSourceCreateWithURL(url as CFURL, [kCGImageSourceShouldCache: false] as CFDictionary) else { return nil }
        let options: [CFString: Any] = [
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceThumbnailMaxPixelSize: maxPixel,
            kCGImageSourceShouldCacheImmediately: true,
        ]
        return CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary)
    }

    static func videoPoster(url: URL, maxPixel: Int = 1600) -> CGImage? {
        let asset = AVURLAsset(url: url)
        let gen = AVAssetImageGenerator(asset: asset)
        gen.appliesPreferredTrackTransform = true
        gen.maximumSize = CGSize(width: maxPixel, height: maxPixel)
        return try? gen.copyCGImage(at: .zero, actualTime: nil)
    }

    static func maybeDelayScan() {
        if let raw = ProcessInfo.processInfo.environment["OPENPHOTOS_SCAN_DELAY"], let delay = Double(raw), delay > 0 {
            Thread.sleep(forTimeInterval: delay)
        }
    }

    static func loadPhoto(url: URL, areaWidth: CGFloat, areaHeight: CGFloat, scale: CGFloat, zoom: CGFloat?) -> (image: CGImage, size: CGSize)? {
        guard let source = CGImageSourceCreateWithURL(url as CFURL, [kCGImageSourceShouldCache: false] as CFDictionary),
              let props = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any] else { return nil }
        let rawW = (props[kCGImagePropertyPixelWidth] as? NSNumber)?.doubleValue ?? 0
        let rawH = (props[kCGImagePropertyPixelHeight] as? NSNumber)?.doubleValue ?? 0
        let orientation = (props[kCGImagePropertyOrientation] as? NSNumber)?.intValue ?? 1
        let size = [5, 6, 7, 8].contains(orientation) ? CGSize(width: rawH, height: rawW) : CGSize(width: rawW, height: rawH)
        let longest = max(size.width, size.height)
        let fit = min(areaWidth / max(size.width, 1), areaHeight / max(size.height, 1))
        let pointScale = zoom ?? min(fit, 1 / max(scale, 1))
        let requested = max(64, Int(ceil(longest * pointScale * max(scale, 1))))
        let maxPixel = Int(min(longest, CGFloat(requested)))
        let options: [CFString: Any] = [
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceThumbnailMaxPixelSize: max(maxPixel, 64),
            kCGImageSourceShouldCacheImmediately: true,
        ]
        guard let image = CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary) else { return nil }
        return (image, size)
    }
}

final class ThumbCache {
    static let shared = ThumbCache()
    private let cache = NSCache<NSString, CGImageBox>()
    private let queue = DispatchQueue(label: "openphotos.thumbs", qos: .utility)
    private var inflight = Set<String>()
    private var pending: [(String, URL, Int, Bool, (CGImage?) -> Void)] = []
    private var active = 0

    init() {
        cache.totalCostLimit = 36 * 1024 * 1024
        cache.countLimit = 480
    }

    func image(for url: URL, pixels: Int) -> CGImage? {
        cache.object(forKey: key(url, pixels) as NSString)?.image
    }

    func request(url: URL, pixels: Int, video: Bool, done: @escaping (CGImage?) -> Void) {
        let id = key(url, pixels)
        if let cached = cache.object(forKey: id as NSString)?.image {
            done(cached)
            return
        }
        queue.async {
            if self.inflight.contains(id) { return }
            if self.pending.count >= 24 { self.pending.removeFirst() }
            self.pending.append((id, url, pixels, video, done))
            self.pump()
        }
    }

    func dropOffscreen(keeping: Set<URL>) {
        // NSCache evicts under pressure; explicit drops happen on memory warnings from the viewer.
        _ = keeping
    }

    private func pump() {
        while active < 2, !pending.isEmpty {
            let job = pending.removeFirst()
            inflight.insert(job.0)
            active += 1
            DispatchQueue.global(qos: .utility).async {
                let image = job.3 ? Media.videoPoster(url: job.1, maxPixel: job.2) : Media.thumbnail(url: job.1, maxPixel: job.2)
                if let image {
                    let cost = image.bytesPerRow * image.height
                    self.cache.setObject(CGImageBox(image), forKey: job.0 as NSString, cost: cost)
                }
                DispatchQueue.main.async { job.4(image) }
                self.queue.async {
                    self.inflight.remove(job.0)
                    self.active -= 1
                    self.pump()
                }
            }
        }
    }

    private func key(_ url: URL, _ pixels: Int) -> String {
        "\(url.path)|\(pixels)"
    }
}

final class CGImageBox: NSObject {
    let image: CGImage
    init(_ image: CGImage) { self.image = image }
}
