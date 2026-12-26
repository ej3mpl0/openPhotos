import AVFoundation
import CryptoKit
import CoreMedia
import CoreVideo
import Foundation
import ImageIO

@main
struct CheckSave {
    static func main() throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent("openphotos-save-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: root) }

        let source = root.appendingPathComponent("original.jpg")
        try FileManager.default.copyItem(at: URL(fileURLWithPath: "assets/braies.jpg"), to: source)
        let before = try Data(contentsOf: source)
        let preexisting = Set(try FileManager.default.contentsOfDirectory(atPath: root.path))

        let copy = root.appendingPathComponent("copy.jpg")
        try PhotoExport.saveCopy(source: source, turns: 0, crop: nil, strokes: [], to: copy)
        try assertUnchanged(source, before, "original changed after a successful copy")
        try assertOpensPhoto(copy)
        try assertNoNewResidue(in: root, allowed: preexisting.union(["copy.jpg"]))

        try rejectsOverwrite(source: source, destination: source, before: before, label: "saving onto the original was accepted")

        let alias = root.appendingPathComponent("alias.jpg")
        try FileManager.default.createSymbolicLink(at: alias, withDestinationURL: source)
        try rejectsOverwrite(source: source, destination: alias, before: before, label: "saving through a symlink to the original was accepted")

        let hard = root.appendingPathComponent("hard.jpg")
        try FileManager.default.linkItem(at: source, to: hard)
        try rejectsOverwrite(source: source, destination: hard, before: before, label: "saving through a hard link to the original was accepted")

        let missing = root.appendingPathComponent("missing/copy.jpg")
        do {
            try PhotoExport.saveCopy(source: source, turns: 0, crop: nil, strokes: [], to: missing)
            throw CheckError("saving into a missing folder succeeded")
        } catch is CheckError {
            throw CheckError("saving into a missing folder succeeded")
        } catch {}
        try assertUnchanged(source, before, "original changed after a failed save")

        let named = root.appendingPathComponent("copia.jpg")
        let witnessFile = root.appendingPathComponent(".copia.jpg.partial")
        let witnessBytes = Data("witness-file".utf8)
        try witnessBytes.write(to: witnessFile)
        try PhotoExport.saveCopy(source: source, turns: 0, crop: nil, strokes: [], to: named)
        guard try Data(contentsOf: witnessFile) == witnessBytes else { throw CheckError("witness file beside copia.jpg changed") }
        try assertOpensPhoto(named)

        let folderCopy = root.appendingPathComponent("folder-copy.jpg")
        let witnessFolder = root.appendingPathComponent(".folder-copy.jpg.partial")
        try FileManager.default.createDirectory(at: witnessFolder, withIntermediateDirectories: true)
        let nested = witnessFolder.appendingPathComponent("keep.txt")
        let nestedBytes = Data("witness-folder".utf8)
        try nestedBytes.write(to: nested)
        try PhotoExport.saveCopy(source: source, turns: 0, crop: nil, strokes: [], to: folderCopy)
        guard try Data(contentsOf: nested) == nestedBytes else { throw CheckError("witness folder beside the copy changed") }
        try assertOpensPhoto(folderCopy)

        let previous = root.appendingPathComponent("previous.jpg")
        let previousBytes = Data("previous-destination".utf8)
        try previousBytes.write(to: previous)
        PhotoExport.testFailAfterTemporary = true
        do {
            try PhotoExport.saveCopy(source: source, turns: 0, crop: nil, strokes: [], to: previous)
            throw CheckError("a forced failure after the temporary still published")
        } catch is CheckError {
            throw CheckError("a forced failure after the temporary still published")
        } catch {}
        PhotoExport.testFailAfterTemporary = false
        guard try Data(contentsOf: previous) == previousBytes else { throw CheckError("previous destination changed after a failed photo save") }
        try assertUnchanged(source, before, "original changed after a failed photo save")

        let clip = root.appendingPathComponent("clip.mp4")
        try writeClip(to: clip, seconds: 2.0, withAudio: true)
        let clipBefore = try Data(contentsOf: clip)
        let withAudio = root.appendingPathComponent("clip-audio.mp4")
        try exportAndWait(source: clip, start: 0.2, end: 1.4, keepAudio: true, to: withAudio)
        try assertUnchanged(clip, clipBefore, "original video changed after an audio clip")
        try assertOpensVideo(withAudio)
        guard PhotoExport.audioTrackCount(withAudio) == 1 else { throw CheckError("clip with Keep audio is missing its audio track") }

        let silent = root.appendingPathComponent("clip-silent.mp4")
        try exportAndWait(source: clip, start: 0.2, end: 1.4, keepAudio: false, to: silent)
        try assertUnchanged(clip, clipBefore, "original video changed after a silent clip")
        try assertOpensVideo(silent)
        guard PhotoExport.audioTrackCount(silent) == 0 else { throw CheckError("clip without Keep audio still has an audio track") }

        try rejectsVideoOverwrite(source: clip, destination: clip, before: clipBefore)

        let previousClip = root.appendingPathComponent("previous.mp4")
        let previousClipBytes = Data("previous-clip".utf8)
        try previousClipBytes.write(to: previousClip)
        PhotoExport.testFailAfterTemporary = true
        do {
            try exportAndWait(source: clip, start: 0.1, end: 0.8, keepAudio: true, to: previousClip)
            throw CheckError("a forced video failure still published")
        } catch is CheckError {
            throw CheckError("a forced video failure still published")
        } catch {}
        PhotoExport.testFailAfterTemporary = false
        guard try Data(contentsOf: previousClip) == previousClipBytes else { throw CheckError("previous clip destination changed after a failed export") }

        let cancelled = root.appendingPathComponent("cancelled.mp4")
        let cancelledBytes = Data("cancelled-destination".utf8)
        try cancelledBytes.write(to: cancelled)
        let longClip = root.appendingPathComponent("long.mp4")
        try writeClip(to: longClip, seconds: 12.0, withAudio: true, width: 1280, height: 720)
        let longBefore = try Data(contentsOf: longClip)
        let finished = DispatchSemaphore(value: 0)
        var cancelError: Error?
        PhotoExport.exportClip(source: longClip, start: 0, end: 12, keepAudio: true, to: cancelled) { error in
            cancelError = error
            finished.signal()
        }
        PhotoExport.cancelExport()
        try wait(finished, timeout: 30, label: "cancelled clip export")
        guard cancelError != nil else { throw CheckError("cancelling a clip export reported success") }
        guard try Data(contentsOf: cancelled) == cancelledBytes else { throw CheckError("previous destination changed after a cancelled clip") }
        try assertUnchanged(longClip, longBefore, "original video changed after a cancelled export")

        let leftovers = try FileManager.default.contentsOfDirectory(atPath: root.path).filter { $0.hasSuffix(".partial") && $0 != ".copia.jpg.partial" && $0 != ".folder-copy.jpg.partial" }
        guard leftovers.isEmpty else { throw CheckError("temporary export was left behind") }

        let swapped = root.appendingPathComponent("swapped.jpg")
        try Data("before-swap".utf8).write(to: swapped)
        PhotoExport.testBeforePublish = {
            try? FileManager.default.removeItem(at: swapped)
            try? Data("after-swap".utf8).write(to: swapped)
        }
        do {
            try PhotoExport.saveCopy(source: source, turns: 0, crop: nil, strokes: [], to: swapped)
            throw CheckError("a destination replaced during save was overwritten")
        } catch is CheckError {
            throw CheckError("a destination replaced during save was overwritten")
        } catch {}
        PhotoExport.testBeforePublish = nil
        guard try Data(contentsOf: swapped) == Data("after-swap".utf8) else { throw CheckError("replacement destination was changed") }

        let again = root.appendingPathComponent("after-cancel.mp4")
        try exportAndWait(source: clip, start: 0.1, end: 0.8, keepAudio: true, to: again)
        try assertOpensVideo(again)

        let square = root.appendingPathComponent("square.jpg")
        try PhotoExport.saveCopy(source: source, turns: 0, crop: CGRect(x: 0.1, y: 0.1, width: 0.5, height: 0.5 * 960 / 720), strokes: [], to: square)
        guard let squareImage = Media.thumbnail(url: square, maxPixel: 4000) else { throw CheckError("square crop did not open") }
        guard abs(squareImage.width - squareImage.height) <= 2 else { throw CheckError("1:1 crop was not square: \(squareImage.width)x\(squareImage.height)") }

        let turned = root.appendingPathComponent("turned.jpg")
        try PhotoExport.saveCopy(source: source, turns: 1, crop: nil, strokes: [], to: turned)
        guard let turnedImage = Media.thumbnail(url: turned, maxPixel: 4000) else { throw CheckError("rotated copy did not open") }
        guard turnedImage.width == 720, turnedImage.height == 960 else { throw CheckError("rotated copy was \(turnedImage.width)x\(turnedImage.height)") }

        let rotatedSquare = root.appendingPathComponent("rotated-square.jpg")
        try PhotoExport.saveCopy(source: source, turns: 1, crop: CGRect(x: 0, y: 0, width: 1, height: 1), strokes: [], to: rotatedSquare)
        guard let rotatedSquareImage = Media.thumbnail(url: rotatedSquare, maxPixel: 4000) else { throw CheckError("rotated full crop did not open") }
        // A 1:1 selection is applied by the viewer before save. This check stores the turned size the crop math must use.
        guard rotatedSquareImage.width == 720, rotatedSquareImage.height == 960 else { throw CheckError("turned full frame was \(rotatedSquareImage.width)x\(rotatedSquareImage.height)") }

        let side = min(720, 960)
        let squareCrop = CGRect(x: (720 - CGFloat(side)) / 2 / 720, y: (960 - CGFloat(side)) / 2 / 960, width: CGFloat(side) / 720, height: CGFloat(side) / 960)
        let turnedCrop = root.appendingPathComponent("turned-1x1.jpg")
        try PhotoExport.saveCopy(source: source, turns: 1, crop: squareCrop, strokes: [], to: turnedCrop)
        guard let turnedCropImage = Media.thumbnail(url: turnedCrop, maxPixel: 4000) else { throw CheckError("turned 1:1 crop did not open") }
        guard abs(turnedCropImage.width - turnedCropImage.height) <= 1 else { throw CheckError("turned 1:1 crop was \(turnedCropImage.width)x\(turnedCropImage.height)") }

        print("save-a-copy checks passed")
    }

    static func rejectsOverwrite(source: URL, destination: URL, before: Data, label: String) throws {
        do {
            try PhotoExport.saveCopy(source: source, turns: 0, crop: nil, strokes: [], to: destination)
            throw CheckError(label)
        } catch is CheckError {
            throw CheckError(label)
        } catch {}
        try assertUnchanged(source, before, "original changed after \(label)")
    }

    static func rejectsVideoOverwrite(source: URL, destination: URL, before: Data) throws {
        do {
            try exportAndWait(source: source, start: 0, end: 0.5, keepAudio: true, to: destination)
            throw CheckError("saving a clip onto the original was accepted")
        } catch is CheckError {
            throw CheckError("saving a clip onto the original was accepted")
        } catch {}
        try assertUnchanged(source, before, "original video changed after a rejected overwrite")
    }

    static func exportAndWait(source: URL, start: Double, end: Double, keepAudio: Bool, to destination: URL) throws {
        let finished = DispatchSemaphore(value: 0)
        var result: Error?
        PhotoExport.exportClip(source: source, start: start, end: end, keepAudio: keepAudio, to: destination) { error in
            result = error
            finished.signal()
        }
        try wait(finished, timeout: 30, label: "clip export")
        if let result { throw result }
    }

    static func wait(_ finished: DispatchSemaphore, timeout: TimeInterval = 30, label: String = "export") throws {
        let deadline = Date().addingTimeInterval(timeout)
        while finished.wait(timeout: .now() + 0.05) == .timedOut {
            if Date() > deadline { throw CheckError("\(label) stalled") }
            RunLoop.current.run(until: Date().addingTimeInterval(0.05))
        }
    }

    static func assertUnchanged(_ url: URL, _ before: Data, _ message: String) throws {
        guard try Data(contentsOf: url) == before else { throw CheckError(message) }
    }

    static func assertOpensPhoto(_ url: URL) throws {
        guard Media.thumbnail(url: url, maxPixel: 64) != nil else { throw CheckError("saved photo did not open") }
    }

    static func assertOpensVideo(_ url: URL) throws {
        guard Media.videoPoster(url: url) != nil else { throw CheckError("saved clip did not open") }
        let duration = AVURLAsset(url: url).duration.seconds
        guard duration.isFinite, duration > 0.4 else { throw CheckError("saved clip has no duration") }
    }

    static func assertNoNewResidue(in root: URL, allowed: Set<String>) throws {
        let now = Set(try FileManager.default.contentsOfDirectory(atPath: root.path))
        let extra = now.subtracting(allowed)
        guard extra.isEmpty else { throw CheckError("unexpected files after save: \(extra.sorted())") }
    }

    static func writeClip(to url: URL, seconds: Double, withAudio: Bool, width: Int = 320, height: Int = 240) throws {
        if let ffmpeg = ["/opt/homebrew/bin/ffmpeg", "/usr/local/bin/ffmpeg", "/usr/bin/ffmpeg"].first(where: { FileManager.default.isExecutableFile(atPath: $0) }) {
            let process = Process()
            process.executableURL = URL(fileURLWithPath: ffmpeg)
            var arguments = ["-y", "-f", "lavfi", "-i", "testsrc=size=\(width)x\(height):rate=24"]
            if withAudio {
                arguments += ["-f", "lavfi", "-i", "sine=frequency=440:sample_rate=44100"]
            }
            arguments += ["-t", String(seconds), "-c:v", "libx264", "-pix_fmt", "yuv420p"]
            if withAudio {
                arguments += ["-c:a", "aac", "-shortest"]
            } else {
                arguments += ["-an"]
            }
            arguments.append(url.path)
            process.arguments = arguments
            process.standardOutput = FileHandle.nullDevice
            process.standardError = FileHandle.nullDevice
            try process.run()
            process.waitUntilExit()
            guard process.terminationStatus == 0, FileManager.default.fileExists(atPath: url.path) else {
                throw CheckError("couldn't create a disposable test clip")
            }
            return
        }
        try writeClipWithAssetWriter(to: url, seconds: seconds, withAudio: withAudio, width: width, height: height)
    }

    static func writeClipWithAssetWriter(to url: URL, seconds: Double, withAudio: Bool, width: Int, height: Int) throws {
        let writer = try AVAssetWriter(outputURL: url, fileType: .mp4)
        let videoInput = AVAssetWriterInput(mediaType: .video, outputSettings: [
            AVVideoCodecKey: AVVideoCodecType.h264,
            AVVideoWidthKey: width,
            AVVideoHeightKey: height,
        ])
        videoInput.expectsMediaDataInRealTime = false
        let adaptor = AVAssetWriterInputPixelBufferAdaptor(assetWriterInput: videoInput, sourcePixelBufferAttributes: [
            kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_32BGRA,
            kCVPixelBufferWidthKey as String: width,
            kCVPixelBufferHeightKey as String: height,
        ])
        writer.add(videoInput)
        var audioInput: AVAssetWriterInput?
        if withAudio {
            let input = AVAssetWriterInput(mediaType: .audio, outputSettings: [
                AVFormatIDKey: kAudioFormatMPEG4AAC,
                AVSampleRateKey: 44100,
                AVNumberOfChannelsKey: 1,
                AVEncoderBitRateKey: 64000,
            ])
            input.expectsMediaDataInRealTime = false
            writer.add(input)
            audioInput = input
        }
        guard writer.startWriting(), writer.status == .writing else {
            throw CheckError(writer.error?.localizedDescription ?? "couldn't start the test clip writer")
        }
        writer.startSession(atSourceTime: .zero)
        let fps: Int32 = 24
        let frames = max(1, Int(seconds * Double(fps)))
        let videoDone = DispatchSemaphore(value: 0)
        let audioDone = DispatchSemaphore(value: 0)
        var frame = 0
        var videoFinished = false
        var writerError: String?
        videoInput.requestMediaDataWhenReady(on: DispatchQueue(label: "openphotos.test.video")) {
            while videoInput.isReadyForMoreMediaData {
                if frame >= frames {
                    if !videoFinished {
                        videoFinished = true
                        videoInput.markAsFinished()
                        videoDone.signal()
                    }
                    return
                }
                var buffer: CVPixelBuffer?
                if let pool = adaptor.pixelBufferPool {
                    CVPixelBufferPoolCreatePixelBuffer(kCFAllocatorDefault, pool, &buffer)
                } else {
                    CVPixelBufferCreate(kCFAllocatorDefault, width, height, kCVPixelFormatType_32BGRA, nil, &buffer)
                }
                guard let buffer else {
                    writerError = "couldn't allocate a test frame"
                    videoInput.markAsFinished()
                    videoDone.signal()
                    return
                }
                CVPixelBufferLockBaseAddress(buffer, [])
                if let base = CVPixelBufferGetBaseAddress(buffer) {
                    memset(base, Int32(40 + frame % 80), CVPixelBufferGetDataSize(buffer))
                }
                CVPixelBufferUnlockBaseAddress(buffer, [])
                if !adaptor.append(buffer, withPresentationTime: CMTime(value: CMTimeValue(frame), timescale: fps)) {
                    writerError = writer.error?.localizedDescription ?? "couldn't append a test frame"
                    videoInput.markAsFinished()
                    videoDone.signal()
                    return
                }
                frame += 1
            }
        }
        if let audioInput {
            var written = 0
            var audioFinished = false
            let total = max(1, Int(seconds * 44100))
            audioInput.requestMediaDataWhenReady(on: DispatchQueue(label: "openphotos.test.audio")) {
                while audioInput.isReadyForMoreMediaData {
                    if written >= total {
                        if !audioFinished {
                            audioFinished = true
                            audioInput.markAsFinished()
                            audioDone.signal()
                        }
                        return
                    }
                    let count = min(1024, total - written)
                    guard let sample = try? makeAudio(sampleCount: count, startSample: written) else {
                        writerError = "couldn't make test audio"
                        audioInput.markAsFinished()
                        audioDone.signal()
                        return
                    }
                    if !audioInput.append(sample) {
                        writerError = writer.error?.localizedDescription ?? "couldn't append test audio"
                        audioInput.markAsFinished()
                        audioDone.signal()
                        return
                    }
                    written += count
                }
            }
        } else {
            audioDone.signal()
        }
        try wait(videoDone, timeout: 30, label: "video writer")
        try wait(audioDone, timeout: 30, label: "audio writer")
        if let writerError { throw CheckError(writerError) }
        let finished = DispatchSemaphore(value: 0)
        writer.finishWriting { finished.signal() }
        try wait(finished, timeout: 30, label: "clip writer finish")
        guard writer.status == .completed else { throw CheckError(writer.error?.localizedDescription ?? "test clip failed") }
    }

    static func makeAudio(sampleCount: Int, startSample: Int) throws -> CMSampleBuffer? {
        var samples = [Int16](repeating: 0, count: sampleCount)
        for i in 0..<sampleCount {
            let t = Double(startSample + i) / 44100
            samples[i] = Int16((sin(t * 440 * 2 * Double.pi) * 8000).rounded())
        }
        var block: CMBlockBuffer?
        let bytes = sampleCount * MemoryLayout<Int16>.size
        CMBlockBufferCreateWithMemoryBlock(allocator: kCFAllocatorDefault, memoryBlock: nil, blockLength: bytes, blockAllocator: kCFAllocatorDefault, customBlockSource: nil, offsetToData: 0, dataLength: bytes, flags: 0, blockBufferOut: &block)
        guard let block else { return nil }
        samples.withUnsafeBytes { raw in
            _ = CMBlockBufferReplaceDataBytes(with: raw.baseAddress!, blockBuffer: block, offsetIntoDestination: 0, dataLength: bytes)
        }
        var format = AudioStreamBasicDescription(
            mSampleRate: 44100,
            mFormatID: kAudioFormatLinearPCM,
            mFormatFlags: kLinearPCMFormatFlagIsSignedInteger | kLinearPCMFormatFlagIsPacked,
            mBytesPerPacket: 2,
            mFramesPerPacket: 1,
            mBytesPerFrame: 2,
            mChannelsPerFrame: 1,
            mBitsPerChannel: 16,
            mReserved: 0
        )
        var description: CMAudioFormatDescription?
        CMAudioFormatDescriptionCreate(allocator: kCFAllocatorDefault, asbd: &format, layoutSize: 0, layout: nil, magicCookieSize: 0, magicCookie: nil, extensions: nil, formatDescriptionOut: &description)
        var sample: CMSampleBuffer?
        var timing = CMSampleTimingInfo(duration: CMTime(value: 1, timescale: 44100), presentationTimeStamp: CMTime(value: CMTimeValue(startSample), timescale: 44100), decodeTimeStamp: .invalid)
        CMSampleBufferCreate(allocator: kCFAllocatorDefault, dataBuffer: block, dataReady: true, makeDataReadyCallback: nil, refcon: nil, formatDescription: description, sampleCount: sampleCount, sampleTimingEntryCount: 1, sampleTimingArray: &timing, sampleSizeEntryCount: 0, sampleSizeArray: nil, sampleBufferOut: &sample)
        return sample
    }
}

struct CheckError: Error, CustomStringConvertible {
    let description: String
    init(_ description: String) { self.description = description }
}
