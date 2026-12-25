import CryptoKit
import Foundation

@main
struct CheckSave {
    static func main() throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent("openphotos-save-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: root) }

        let source = root.appendingPathComponent("original.jpg")
        try FileManager.default.copyItem(at: URL(fileURLWithPath: "assets/braies.jpg"), to: source)
        let before = try Data(contentsOf: source)

        let copy = root.appendingPathComponent("copy.jpg")
        try PhotoExport.saveCopy(source: source, turns: 0, crop: nil, strokes: [], to: copy)
        let after = try Data(contentsOf: source)
        guard before == after else { throw CheckError("original changed after a successful copy") }
        guard FileManager.default.fileExists(atPath: copy.path) else { throw CheckError("copy was not written") }

        do {
            try PhotoExport.saveCopy(source: source, turns: 0, crop: nil, strokes: [], to: source)
            throw CheckError("saving onto the original was accepted")
        } catch is CheckError {
            throw CheckError("saving onto the original was accepted")
        } catch {}
        guard try Data(contentsOf: source) == before else { throw CheckError("original changed after a rejected overwrite") }

        let alias = root.appendingPathComponent("alias.jpg")
        try FileManager.default.createSymbolicLink(at: alias, withDestinationURL: source)
        do {
            try PhotoExport.saveCopy(source: source, turns: 0, crop: nil, strokes: [], to: alias)
            throw CheckError("saving through a symlink to the original was accepted")
        } catch is CheckError {
            throw CheckError("saving through a symlink to the original was accepted")
        } catch {}
        guard try Data(contentsOf: source) == before else { throw CheckError("original changed after a symlink overwrite") }

        let missing = root.appendingPathComponent("missing/copy.jpg")
        do {
            try PhotoExport.saveCopy(source: source, turns: 0, crop: nil, strokes: [], to: missing)
            throw CheckError("saving into a missing folder succeeded")
        } catch is CheckError {
            throw CheckError("saving into a missing folder succeeded")
        } catch {}
        guard try Data(contentsOf: source) == before else { throw CheckError("original changed after a failed save") }
        let leftovers = try FileManager.default.contentsOfDirectory(atPath: root.path).filter { $0.hasSuffix(".partial") }
        guard leftovers.isEmpty else { throw CheckError("temporary export was left behind") }

        print("save-a-copy checks passed")
    }
}

struct CheckError: Error, CustomStringConvertible {
    let description: String
    init(_ description: String) { self.description = description }
}
