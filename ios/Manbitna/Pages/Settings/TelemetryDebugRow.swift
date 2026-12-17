#if DEBUG && !DEMO
import SwiftUI

/// 032 FR-015, SC-002: a debug build run with the staging DSN can send a test crash and a test error
/// and find them in Sentry. Not in release or demo builds; the labels are developer text, not product copy.
struct TelemetryDebugRow: View {
    private static let errorLabel = "Send test error"
    private static let crashLabel = "Crash the app (test)"

    private struct TestError: Error {}

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            MbButton(Self.errorLabel, variant: .secondary, size: .wide) {
                TelemetryHub.current.capture(TestError(), requestId: nil, clientRequestId: nil)
            }
            MbButton(Self.crashLabel, variant: .secondary, size: .wide) {
                fatalError("telemetry test crash")
            }
        }
    }
}
#endif
