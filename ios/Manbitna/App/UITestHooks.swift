#if DEBUG
import Foundation

/// Launch hooks for the UI tests, read in debug and demo builds only (ios/TESTING.md, "UI test launch hooks").
enum UITestHooks {
    /// `MANBITNA_UI_REVOKE_SESSION=1`: the app's own session is signed out on the school at launch, before
    /// the app asks who it is, while the phone keeps the token. The next request is answered `401`, so the
    /// app goes through its real expired-session path (research R4) with its offline work still on disk.
    static var revokesSessionAtLaunch: Bool {
        ProcessInfo.processInfo.environment["MANBITNA_UI_REVOKE_SESSION"] == "1"
    }

    /// The 001 sign-out for `token`, sent outside the app's own client so the app does not forget the token.
    /// Offline or refused: nothing happens (the test then sees no expiry and fails on its own check).
    static func revokeSession(token: String) async {
        var request = URLRequest(url: API.configuredBaseURL.appendingPathComponent("auth/sign-out"))
        request.httpMethod = "POST"
        request.timeoutInterval = 5
        request.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")
        _ = try? await URLSession(configuration: .ephemeral).data(for: request)
    }
}
#endif
