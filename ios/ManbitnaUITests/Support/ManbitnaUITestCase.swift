import XCTest

/// The language the app should show. The app never follows the phone's language (research R10), so
/// `-AppleLanguages` has no effect on it: the helper sets the launch environment `MANBITNA_UI_LANGUAGE`
/// (`ar`, `fr` or `en`), which the app reads at start-up in debug and demo builds and uses as the
/// effective language before any person or school preference is known.
enum UILanguage: String {
    case ar, fr, en

    var isRightToLeft: Bool { self == .ar }
}

/// The appearance the app should show. A headless simulator ignores `XCUIDevice.shared.appearance` and
/// `simctl ui appearance`, so the helper sets the launch environment `MANBITNA_UI_APPEARANCE`, which the
/// app reads in debug and demo builds and applies before any person preference (`AppModel.appearance`).
enum UIAppearance: String {
    case light, dark
}

/// What the app is connected to. A launch cannot change the connection of a running app, so
/// "no connection" is a relaunch with another `MANBITNA_API_URL` (see `ManbitnaUITestCase.relaunch`).
enum UIConnection {
    /// The devserver named by `MANBITNA_TEST_API_URL`.
    case server
    /// A port nothing listens on: every request is refused at once and reads as offline.
    case none
    case url(URL)
}

/// One way to start the app: connection, language, text size, appearance.
struct AppLaunch {
    var connection: UIConnection = .server
    var language: UILanguage = .ar
    /// Accessibility XXXL, the largest Dynamic Type size (FR-025).
    var largestText = false
    /// `nil` leaves the appearance to the app (the person's preference, else the system's).
    var appearance: UIAppearance?
    /// Signs this phone's session out on the school at launch while the phone keeps its token, so the app's
    /// next request is answered `401` and it goes through its expired-session path (V2b, research R4).
    /// Needs the connection `.server`; the pending register stays on disk.
    var revokeSession = false
    /// Extra launch environment.
    var environment: [String: String] = [:]

    @MainActor
    func makeApp() throws -> XCUIApplication {
        let app = XCUIApplication()
        var env = environment
        env["MANBITNA_API_URL"] = try apiURL().absoluteString
        env["MANBITNA_UI_LANGUAGE"] = language.rawValue
        if let appearance { env["MANBITNA_UI_APPEARANCE"] = appearance.rawValue }
        if revokeSession { env["MANBITNA_UI_REVOKE_SESSION"] = "1" }
        app.launchEnvironment.merge(env) { _, new in new }
        if largestText {
            app.launchArguments += ["-UIPreferredContentSizeCategoryName", "UICTContentSizeCategoryAccessibilityXXXL"]
        }
        return app
    }

    private func apiURL() throws -> URL {
        switch connection {
        case .url(let url):
            return url
        case .none:
            // The port is found once per run so the relaunch after "no connection" reuses it.
            return URL(string: "http://127.0.0.1:\(UIConnectionPorts.closed)/api/v1")!
        case .server:
            guard let url = TestServer.apiURL else {
                throw XCTSkip("MANBITNA_TEST_API_URL is not set: start a devserver with ios/scripts/devserver.sh")
            }
            return url
        }
    }
}

enum UIConnectionPorts {
    static let closed = ClosedPort.find()
}

/// Base class of the UI tests: launching, the appearance, the accessibility audit and the RTL order.
@MainActor
class ManbitnaUITestCase: XCTestCase {
    private(set) var app: XCUIApplication!

    override func setUp() async throws {
        continueAfterFailure = false
    }

    /// Starts the app with `launch` and waits until it runs. The previous instance is terminated first.
    @discardableResult
    func launch(_ launch: AppLaunch = AppLaunch()) throws -> XCUIApplication {
        try self.launch(launch.makeApp())
    }

    @discardableResult
    func launch(_ next: XCUIApplication) throws -> XCUIApplication {
        app?.terminate()
        next.launch()
        XCTAssertTrue(next.wait(for: .runningForeground, timeout: 15), "the app did not start")
        app = next
        return next
    }

    /// Simulates loss of connection (or its return) by relaunching with another `MANBITNA_API_URL`.
    ///
    /// Trade-off: there is no control channel to the devserver, and a simulator has no airplane-mode
    /// switch for tests, so the connection of a *running* app cannot be cut. A relaunch loses in-memory
    /// state and re-runs launch: whatever must survive (the session in the Keychain, the pending
    /// register, drafts) has to survive on disk, which is the very claim the offline journeys test
    /// (V2, V2c). It cannot show how the app reacts to a connection that drops mid-request; that is
    /// covered by the unit tests of the sync engine (retry, timeout) and by device check D5.
    @discardableResult
    func relaunch(_ launch: AppLaunch) throws -> XCUIApplication {
        try self.launch(launch)
    }

    /// Runs the accessibility audit (labels, contrast, Dynamic Type clipping, hit regions, element
    /// descriptions) on the current screen and records each issue as a failure, naming the element.
    /// `ignoring` lets a test accept a known issue, with a reason, instead of hiding the audit.
    func performAccessibilityAudit(
        for types: XCUIAccessibilityAuditType = .all,
        ignoring: @escaping (XCUIAccessibilityAuditIssue) -> Bool = { _ in false },
        file: StaticString = #filePath, line: UInt = #line
    ) throws {
        try app.performAccessibilityAudit(for: types) { issue in
            if ignoring(issue) { return true }
            let element = issue.element.map { "\($0.elementType) '\($0.label)' \($0.frame)" } ?? "no element"
            XCTFail(
                "Accessibility audit: \(issue.compactDescription): \(issue.detailedDescription) (\(element))",
                file: file, line: line
            )
            return true
        }
    }

    /// In a right-to-left language the first element is the rightmost: each element's centre lies to
    /// the right of the next one's.
    func assertRightToLeft(
        _ elements: [XCUIElement], file: StaticString = #filePath, line: UInt = #line
    ) {
        assertHorizontalOrder(elements, rightToLeft: true, file: file, line: line)
    }

    /// In a left-to-right language the first element is the leftmost.
    func assertLeftToRight(
        _ elements: [XCUIElement], file: StaticString = #filePath, line: UInt = #line
    ) {
        assertHorizontalOrder(elements, rightToLeft: false, file: file, line: line)
    }

    private func assertHorizontalOrder(
        _ elements: [XCUIElement], rightToLeft: Bool, file: StaticString, line: UInt
    ) {
        XCTAssertGreaterThanOrEqual(elements.count, 2, "an order needs at least two elements", file: file, line: line)
        for element in elements {
            XCTAssertTrue(element.waitForExistence(timeout: 5), "missing element: \(element)", file: file, line: line)
        }
        for (first, next) in zip(elements, elements.dropFirst()) {
            let a = first.frame.midX
            let b = next.frame.midX
            let ordered = rightToLeft ? a > b : a < b
            XCTAssertTrue(
                ordered,
                "\(rightToLeft ? "right-to-left" : "left-to-right") order broken: '\(first.label)' at x=\(a), then '\(next.label)' at x=\(b)",
                file: file, line: line
            )
        }
    }
}
