import Foundation
import os

/// What the app reports about itself (032 FR-011): screen names, named actions, API calls as an
/// operation name plus status, and crashes. Nothing here takes free text: a caller can only pass a
/// screen name, an action name, an operation id and numbers. Android twin: `obs/Telemetry.kt`.
protocol Telemetry: Sendable {
    /// A destination change (breadcrumb category `screen`).
    func screen(_ name: String)
    /// One of the named write actions (breadcrumb category `action`): register_save, send, decide, import_apply.
    func action(_ name: String)
    /// One API call (breadcrumb category `api`): the generated operation id, never a URL.
    func api(operation: String, status: Int)
    /// 032 FR-042: tags `school`, `role`, `membership` and the account as user; all nil clears them.
    func setScope(school: String?, role: String?, membership: String?, account: String?, email: String?)
    /// A handled error, with the server `X-Request-ID` and the app's `X-Client-Request-ID` of the call (032 FR-014).
    func capture(_ error: any Error, requestId: String?, clientRequestId: String?)
}

/// The default, and the only implementation of the demo build and of any build without a DSN.
struct NoTelemetry: Telemetry {
    func screen(_ name: String) {}
    func action(_ name: String) {}
    func api(operation: String, status: Int) {}
    func setScope(school: String?, role: String?, membership: String?, account: String?, email: String?) {}
    func capture(_ error: any Error, requestId: String?, clientRequestId: String?) {}
}

/// The one place the app reaches telemetry from, as `ManbitnaApi` is the one place Android does.
enum TelemetryHub {
    private static let box = OSAllocatedUnfairLock<any Telemetry>(initialState: NoTelemetry())
    static var current: any Telemetry { box.withLock { $0 } }
    static func install(_ telemetry: any Telemetry) { box.withLock { $0 = telemetry } }

    /// `com.manbitna.app@<version>+<build>`, the same string on both apps (032 FR-015).
    static func release(version: String, build: String) -> String { "com.manbitna.app@\(version)+\(build)" }

    /// `NoTelemetry` unless this is a non-demo build with a DSN (032 R15, FR-017).
    static func resolve(dsn: String?, demo: Bool, release: String) -> any Telemetry {
        let dsn = dsn?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        guard !demo, !dsn.isEmpty else { return NoTelemetry() }
        return SentryTelemetry(dsn: dsn, release: release)
    }

    /// Reads the DSN and version from the bundle (`MANBITNA_SENTRY_DSN` in `ios/Config`) and installs the result.
    static func start(bundle: Bundle = .main) {
        #if DEMO
        let demo = true
        #else
        let demo = false
        #endif
        let info = bundle.infoDictionary
        let release = release(
            version: info?["CFBundleShortVersionString"] as? String ?? "0",
            build: info?["CFBundleVersion"] as? String ?? "0")
        install(resolve(dsn: info?["ManbitnaSentryDSN"] as? String, demo: demo, release: release))
    }
}
