import Foundation
import Testing
@testable import Manbitna

/// 032 FR-017: the demo build never reports, even with a DSN; a build without one resolves to `NoTelemetry`.
struct DemoTelemetryTests {
    private let dsn = "https://key@o0.ingest.sentry.example/1"

    @Test func demoIgnoresADsn() {
        #expect(TelemetryHub.resolve(dsn: dsn, demo: true, release: "r") is NoTelemetry)
    }

    @Test func emptyOrMissingDsnIsNoTelemetry() {
        #expect(TelemetryHub.resolve(dsn: "", demo: false, release: "r") is NoTelemetry)
        #expect(TelemetryHub.resolve(dsn: "  ", demo: false, release: "r") is NoTelemetry)
        #expect(TelemetryHub.resolve(dsn: nil, demo: false, release: "r") is NoTelemetry)
    }

    @Test func demoBuildBundleCarriesNoDsn() {
        #if DEMO
        #expect((Bundle.main.object(forInfoDictionaryKey: "ManbitnaSentryDSN") as? String ?? "").isEmpty)
        #endif
    }

    @Test func releaseStringIsTheSameOnBothApps() {
        #expect(TelemetryHub.release(version: "0.1.0", build: "7") == "com.manbitna.app@0.1.0+7")
    }
}
