import XCTest

/// A step that cannot be taken: the test stops there with the reason.
struct StepError: Error, CustomStringConvertible {
    let description: String
}

/// Steps of the demo school's journeys (017 V9, V10): entering as a persona, the demo bar, scrolling and
/// going back, with the labels of the language the app was started in. A struct rather than methods on
/// `ManbitnaUITestCase`, so its names cannot clash with the helpers of other test classes.
@MainActor
struct DemoSteps {
    let app: XCUIApplication
    let labels: UILabels

    /// The messages of `language`. `UILabels` finds the repository from the file that creates it, which
    /// is right only in `Support/`, so tests create it here.
    static func labels(_ language: UILanguage) -> UILabels { UILabels(language) }

    func button(_ id: String, prefix: Bool = false) -> XCUIElement {
        app.buttons.matching(NSPredicate(format: prefix ? "label BEGINSWITH %@" : "label == %@", labels.t(id))).firstMatch
    }

    func any(_ id: String) -> XCUIElement {
        app.descendants(matching: .any).matching(NSPredicate(format: "label == %@", labels.t(id))).firstMatch
    }

    func any(labelContaining text: String) -> XCUIElement {
        app.descendants(matching: .any).matching(NSPredicate(format: "label CONTAINS %@", text)).firstMatch
    }

    func persona(_ name: String) -> XCUIElement {
        app.buttons.matching(NSPredicate(format: "label CONTAINS %@", name)).firstMatch
    }

    /// The entrance's language choice: it shows from the first screen, while the roles below it are built only as
    /// the page scrolls (at the largest text they are far down).
    var entrance: XCUIElement { app.buttons["Français"].firstMatch }

    /// The row of the role sheet, named "role — name": a school page may show the same name elsewhere.
    func roleRow(_ name: String) -> XCUIElement {
        app.buttons.matching(NSPredicate(format: "label CONTAINS %@", "— \(name)")).firstMatch
    }

    /// The tab of the bottom bar (its label may carry an unread count).
    func tab(_ id: String) -> XCUIElement { button(id, prefix: true) }

    func wait(_ what: String, timeout: TimeInterval = 60, _ condition: @escaping () -> Bool) throws {
        let done = XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in condition() }, object: nil)
        guard XCTWaiter().wait(for: [done], timeout: timeout) == .completed else {
            throw StepError(description: "timed out: \(what)\n\(app.debugDescription.prefix(2500))")
        }
    }

    /// Drags the page in the upper half of the window, so a shown keyboard is not the thing dragged; dragging
    /// a page also dismisses the keyboard.
    func drag(up: Bool) {
        let start = app.windows.firstMatch.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: up ? 0.7 : 0.45))
        start.press(
            forDuration: 0.05, thenDragTo: start.withOffset(CGVector(dx: 0, dy: up ? -450 : 400)),
            withVelocity: .slow, thenHoldForDuration: 0
        )
        // Let the page come to rest: an audit of a moving page measures contrast on blurred pixels.
        _ = XCTWaiter().wait(for: [XCTestExpectation(description: "page at rest")], timeout: 1)
    }

    /// Scrolls until `element` is on screen above the bottom bar or keyboard, and
    /// hittable. The position is judged from the frame first: asking `isHittable` of an element that is
    /// scrolled out or under the keyboard fails the test.
    /// `aboveBars: false` is for a sheet, which covers the bottom bar.
    func reveal(_ element: XCUIElement, _ what: String, timeout: TimeInterval = 90, aboveBars: Bool = true) throws {
        let window = app.windows.firstMatch.frame
        func visible() -> Bool {
            guard element.exists else { return false }
            let keyboard = app.keyboards.firstMatch
            let bar = tab("nav-messages")
            let bottom = keyboard.exists ? keyboard.frame.minY : (aboveBars && bar.exists ? bar.frame.minY : window.maxY)
            let middle = element.frame.midY
            return middle > 0 && middle < bottom && element.isHittable
        }
        let deadline = Date().addingTimeInterval(timeout)
        var waited = 0
        var scrolls = 0
        while !visible(), Date() < deadline, scrolls < 16 {
            if app.keyboards.firstMatch.exists {
                // Dragging the page down dismisses the keyboard (`scrollDismissesKeyboard`), which frees what it covered.
                drag(up: false)
                scrolls += 1
            } else if element.exists || waited >= 3 {
                // A lazy list does not build what is far below: scroll towards it once it is not coming by itself.
                drag(up: true)
                scrolls += 1
            } else {
                _ = element.waitForExistence(timeout: 1)
                waited += 1
            }
        }
        guard element.exists else { throw StepError(description: "missing \(what)") }
        guard visible() else { throw StepError(description: "\(what) cannot be reached: \(element.frame)") }
    }

    func tap(_ element: XCUIElement, _ what: String, timeout: TimeInterval = 90, aboveBars: Bool = true) throws {
        try reveal(element, what, timeout: timeout, aboveBars: aboveBars)
        element.tap()
    }

    /// The way back of the open page: its own top bar's back button, or the navigation bar's.
    func backButton() -> XCUIElement {
        let own = button("action-back")
        return own.exists ? own : app.navigationBars.firstMatch.buttons.firstMatch
    }

    func goBack() throws {
        let own = button("action-back")
        let bar = app.navigationBars.firstMatch.buttons.firstMatch
        try wait("a way back", timeout: 10) { own.exists || bar.exists }
        backButton().tap()
    }

    /// Puts the persona named `name` in, from the demo entrance or through the demo bar's role change, and
    /// waits for the role's shell (the header says who is in).
    func enter(_ name: String) throws {
        // By identifier: the demo may open in the school's language, not the one the app was started in.
        let role = app.buttons["demo-bar.role"]
        try wait("the demo entrance or the demo bar", timeout: 40) { entrance.exists || role.exists }
        // The role sheet names its rows "role — name": a school page may show the same name (a teacher in the
        // guardian's next sessions) and is not the row to tap.
        var row = persona(name)
        let viaSheet = role.exists
        if viaSheet {
            role.tap()
            row = roleRow(name)
        }
        // The header says who is in, and changes once the role's shell is open (the previous role's tabs show until then).
        let header = app.buttons["school-header.switch"].firstMatch
        let before = header.exists ? header.value as? String : nil
        try tap(row, name, aboveBars: !viaSheet)
        try wait("\(name)'s shell", timeout: 150) {
            guard header.exists, let now = header.value as? String else { return false }
            return now != before || now.contains(name)
        }
    }

    /// A previous test may have left a demo session on the phone: signing out returns to the entrance.
    func returnToEntrance(listing name: String) throws {
        let role = app.buttons["demo-bar.role"]
        try wait("the demo entrance or the demo bar", timeout: 40) { entrance.exists || role.exists }
        guard role.exists else { return }
        try openAccount()
        try tap(button("action-sign-out"), "sign out")
        try wait("the demo entrance after signing out", timeout: 30) { self.entrance.exists }
    }

    /// Signs the person out of the demo, so the next test starts from the entrance whatever role this one ended in.
    /// Best effort, for a tearDown: the app may not be there any more.
    func signOutIfSignedIn() {
        guard app.state == .runningForeground, app.buttons["demo-bar.role"].exists else { return }
        try? openAccount(timeout: 20)
        try? tap(button("action-sign-out"), "sign out", timeout: 20)
    }

    /// The account page: the header's account button, or, on the office Home (028 M02 app bar), the school row's
    /// switcher, which lists the account.
    func openAccount(timeout: TimeInterval = 30) throws {
        let account = app.buttons["school-header.account"]
        if account.waitForExistence(timeout: 5) {
            try tap(account, "the account page", timeout: timeout)
        } else {
            try tap(app.buttons["school-header.switch"], "the school row", timeout: timeout)
            try tap(button("nav-account"), "the account page", timeout: timeout)
        }
    }

    func openDemoMenuItem(_ id: String) throws {
        try tap(app.buttons[labels.t("demo-bar-menu")].firstMatch, "the demo menu")
        try tap(button(id), id)
    }
}

extension DemoSteps {
    /// Whether `issue` is the audit's Dynamic Type finding on the shell's chrome: the demo bar, the school header and the
    /// bottom bar stop growing at xxxLarge on purpose (like Apple's navigation and tab bars; their items offer the Large
    /// Content Viewer), so the audit reports their text as "partially unsupported". Every other text is the page's own.
    static func isCappedChromeFinding(_ issue: XCUIAccessibilityAuditIssue, in app: XCUIApplication) -> Bool {
        guard issue.auditType == .dynamicType, let frame = issue.element?.frame else { return false }
        let switcher = app.buttons["school-header.switch"].firstMatch
        let demoRole = app.buttons["demo-bar.role"]
        if demoRole.exists, frame.maxY <= demoRole.frame.maxY + 40 { return true }
        if switcher.exists, frame.maxY <= switcher.frame.maxY + 60, frame.minY >= (demoRole.exists ? demoRole.frame.minY - 40 : 0) { return true }
        // The bottom bar: the last 180 points of the screen (its items carry no identifier, so that tests find them by label).
        if frame.minY >= app.windows.firstMatch.frame.maxY - 180 { return true }
        // The office page title is shell chrome, capped like the header and the bottom bar (028 FR-024).
        if issue.element?.identifier == "shell.title" { return true }
        return false
    }

    /// Whether the audit's contrast finding is a pair that measures above WCAG AA on the screenshot (4.5:1, 3:1 for large
    /// text). The audit estimates contrast on the pixels of an element and, over a patterned or translucent ground (the
    /// header band's lattice, a chip's tint) or half under a bar, reports pairs that are fine; `PixelContrast` measures
    /// again, so a pair that is really too faint still fails.
    static func measuredContrastPasses(_ issue: XCUIAccessibilityAuditIssue, in app: XCUIApplication) -> Bool {
        guard issue.auditType == .contrast, let frame = issue.element?.frame else { return false }
        guard let ratio = PixelContrast.ratio(of: frame, in: app.screenshot().image, window: app.windows.firstMatch.frame) else { return false }
        return ratio >= (frame.height >= 32 ? 3 : 4.5)
    }
}
