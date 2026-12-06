import Foundation
import XCTest

/// How a UI test reaches the devserver. The runner process reads `MANBITNA_TEST_API_URL` (the line
/// `ios/scripts/devserver.sh` prints) and `MANBITNA_TEST_MODE` (`demo`, the default, or `fixtures`);
/// both come from the scheme or test plan environment (`Manbitna-Demo` passes them through from the
/// shell that runs `xcodebuild`).
enum TestServer {
    enum Mode: String {
        case demo
        case fixtures
    }

    /// The API base with `/api/v1`, or `nil` when no devserver is configured.
    static var apiURL: URL? {
        guard var raw = ProcessInfo.processInfo.environment["MANBITNA_TEST_API_URL"]?
            .trimmingCharacters(in: .whitespacesAndNewlines), !raw.isEmpty else { return nil }
        while raw.hasSuffix("/") { raw.removeLast() }
        if !raw.hasSuffix("/api/v1") { raw += "/api/v1" }
        return URL(string: raw)
    }

    static var mode: Mode {
        ProcessInfo.processInfo.environment["MANBITNA_TEST_MODE"].flatMap { Mode(rawValue: $0.lowercased()) } ?? .demo
    }

    /// The server root, where `/dev/outbox` lives.
    static var origin: URL? {
        apiURL?.deletingLastPathComponent().deletingLastPathComponent()
    }
}

/// A port nothing listens on, to simulate "no connection": the app's connection is refused at once,
/// which it reports as offline (`TransportFailure.offline`).
enum ClosedPort {
    static func find() -> Int {
        let fd = socket(AF_INET, SOCK_STREAM, 0)
        guard fd >= 0 else { return 1 }
        defer { close(fd) }
        var address = sockaddr_in()
        address.sin_len = UInt8(MemoryLayout<sockaddr_in>.size)
        address.sin_family = sa_family_t(AF_INET)
        address.sin_addr.s_addr = inet_addr("127.0.0.1")
        address.sin_port = 0
        let bound = withUnsafePointer(to: &address) {
            $0.withMemoryRebound(to: sockaddr.self, capacity: 1) { bind(fd, $0, socklen_t(MemoryLayout<sockaddr_in>.size)) }
        }
        guard bound == 0 else { return 1 }
        var length = socklen_t(MemoryLayout<sockaddr_in>.size)
        let named = withUnsafeMutablePointer(to: &address) {
            $0.withMemoryRebound(to: sockaddr.self, capacity: 1) { getsockname(fd, $0, &length) }
        }
        return named == 0 ? Int(UInt16(bigEndian: address.sin_port)) : 1
    }
}
