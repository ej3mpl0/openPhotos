import CryptoKit
import Foundation
import Security

enum PrivateStore {
    private static let service = "com.ej.openphotos.private"
    private static let account = "paths"

    static func loadFavorites() -> Set<String> {
        if let data = read(account: "favorites"), let paths = decode(data) {
            return Set(paths)
        }
        let legacy = UserDefaults.standard.stringArray(forKey: "favorites") ?? []
        if !legacy.isEmpty, saveFavorites(Set(legacy)) {
            UserDefaults.standard.removeObject(forKey: "favorites")
        }
        return Set(legacy)
    }

    @discardableResult
    static func saveFavorites(_ paths: Set<String>) -> Bool {
        guard let sealed = encode(Array(paths)) else { return false }
        return write(sealed, account: "favorites")
    }

    static func loadRecent() -> [String] {
        guard historyEnabled, let data = read(account: "recent"), let paths = decode(data) else { return [] }
        return Array(paths.prefix(8))
    }

    static func rememberRecent(_ path: String) {
        guard historyEnabled else { return }
        var paths = loadRecent().filter { $0 != path }
        paths.insert(path, at: 0)
        if let sealed = encode(Array(paths.prefix(8))) {
            _ = write(sealed, account: "recent")
        }
    }

    static func clearRecent() {
        delete(account: "recent")
    }

    static var historyEnabled: Bool {
        get { UserDefaults.standard.object(forKey: "history") as? Bool ?? true }
        set {
            UserDefaults.standard.set(newValue, forKey: "history")
            if !newValue { clearRecent() }
        }
    }

    private static func encode(_ paths: [String]) -> Data? {
        guard let key = key() else { return nil }
        let plain = try? JSONEncoder().encode(paths)
        guard let plain, let box = try? AES.GCM.seal(plain, using: key) else { return nil }
        return box.combined
    }

    private static func decode(_ data: Data) -> [String]? {
        guard let key = key(), let box = try? AES.GCM.SealedBox(combined: data),
              let plain = try? AES.GCM.open(box, using: key) else { return nil }
        return try? JSONDecoder().decode([String].self, from: plain)
    }

    private static func key() -> SymmetricKey? {
        if let existing = read(account: account), existing.count == 32 {
            return SymmetricKey(data: existing)
        }
        let fresh = SymmetricKey(size: .bits256)
        let data = fresh.withUnsafeBytes { Data($0) }
        guard write(data, account: account) else { return nil }
        return fresh
    }

    private static func read(account: String) -> Data? {
        let query: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
            kSecAttrAccount as String: account,
            kSecReturnData as String: true,
            kSecMatchLimit as String: kSecMatchLimitOne,
            kSecUseAuthenticationUI as String: kSecUseAuthenticationUIFail,
        ]
        var item: CFTypeRef?
        guard SecItemCopyMatching(query as CFDictionary, &item) == errSecSuccess else { return nil }
        return item as? Data
    }

    private static func write(_ data: Data, account: String) -> Bool {
        let query: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
            kSecAttrAccount as String: account,
            kSecUseAuthenticationUI as String: kSecUseAuthenticationUIFail,
        ]
        let update: [String: Any] = [kSecValueData as String: data]
        let updated = SecItemUpdate(query as CFDictionary, update as CFDictionary)
        if updated == errSecSuccess { return true }
        if updated != errSecItemNotFound { return false }
        var add = query
        add[kSecValueData as String] = data
        add[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
        add[kSecUseAuthenticationUI as String] = kSecUseAuthenticationUIFail
        return SecItemAdd(add as CFDictionary, nil) == errSecSuccess
    }

    private static func delete(account: String) {
        let query: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
            kSecAttrAccount as String: account,
        ]
        SecItemDelete(query as CFDictionary)
    }
}
