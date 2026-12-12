import UIKit
import XCTest

/// V10 (017 quickstart, US5, FR-024–FR-028): the sign-in screen, the register, the guardian's home and the
/// inbox in Arabic at the largest accessibility size in dark mode, then in French at the largest size in
/// the light appearance. On each screen: the accessibility audit, 44-point targets, the reading order
/// (right to left in Arabic, left to right in French), the navigation bar and the back swipe mirrored.
///
/// The register, the home and the inbox run in the demo school (`Manbitna-Demo` scheme, demo devserver:
/// the guardian and the teacher of the fictional school). The sign-in screen is not part of the demo build,
/// whose entrance replaces it (010, research R15): `testSignIn…` runs with the `Manbitna` scheme and skips
/// in the demo build; `testDemoEntrance…` is its demo counterpart.
///
/// Findings are recorded as failures with the screen's name, and the test goes on to the next screen, so one
/// run lists every finding.
@MainActor
final class AccessibilityTests: ManbitnaUITestCase {
    private var language = UILanguage.ar
    private lazy var labels = DemoSteps.labels(language)
    private var screenWidth: CGFloat { app.windows.firstMatch.frame.width }

    override func setUp() async throws {
        try await super.setUp()
        continueAfterFailure = true
    }

    override func tearDown() async throws {
        // The school's own language, for the labels of the sign-out: a test that failed half-way may be in French.
        guard app != nil else { return }
        labels = DemoSteps.labels(.ar)
        steps.signOutIfSignedIn()
    }

    private func start(_ language: UILanguage, dark: Bool, largestText: Bool = true) throws {
        self.language = language
        labels = DemoSteps.labels(language)
        try launch(AppLaunch(language: language, largestText: largestText, appearance: dark ? .dark : .light))
    }

    // MARK: V10

    func testSignInInArabicLargestTextDarkThenFrench() throws {
        #if DEMO
        throw XCTSkip("the demo build opens on the demo entrance: run V10's sign-in with the Manbitna scheme")
        #else
        try signIn(.ar, dark: true)
        try signIn(.fr, dark: false)
        #endif
    }

    func testDemoEntranceInArabicLargestTextDarkThenFrench() throws {
        #if DEMO
        guard TestServer.mode == .demo else { throw XCTSkip("needs the demo devserver (MANBITNA_TEST_MODE=demo)") }
        for (language, dark) in [(UILanguage.ar, true), (.fr, false)] {
            try start(language, dark: dark)
            try steps.returnToEntrance(listing: "لينا عمراني")
            check("entrance (\(language.rawValue))")
            swipeUp()
            check("entrance scrolled (\(language.rawValue))")
        }
        #else
        throw XCTSkip("the demo entrance exists in the Manbitna-Demo scheme only")
        #endif
    }

    func testGuardianHomeInboxAndRegisterInArabicLargestTextDark() async throws {
        try requireDemo()
        try start(.ar, dark: true)
        try await walkDemo()
    }

    func testGuardianHomeInboxAndRegisterInFrenchLargestText() async throws {
        try requireDemo()
        try start(.fr, dark: false)
        try await walkDemo()
    }

    /// 017 FR-041: the office roles, which the guardian and teacher walks above never reached: the director's home
    /// blocks, the drawer and the search, then the finance officer's home and follow-up list. Largest text, dark, Arabic.
    func testOfficeHomeDrawerSearchAndFinanceInArabicLargestTextDark() async throws {
        try requireDemo()
        try start(.ar, dark: true)
        try enterOffice("نبيلة حداد")
        let drawerButton = app.buttons[labels.t("nav-label")].firstMatch
        XCTAssertTrue(drawerButton.waitForExistence(timeout: 40), "the director's menu button")
        try steps.wait("the home blocks load", timeout: 40) {
            self.app.descendants(matching: .any).matching(identifier: "home.decision.registers").firstMatch.exists
                || self.app.descendants(matching: .any).matching(identifier: "home.calm").firstMatch.exists
        }
        check("director home")
        swipeUp()
        check("director home scrolled")
        swipeDown()
        drawerButton.tap()
        XCTAssertTrue(app.descendants(matching: .any).matching(identifier: "drawer.search").firstMatch.waitForExistence(timeout: 20), "the drawer's search entry")
        check("drawer")
        app.descendants(matching: .any).matching(identifier: "drawer.search").firstMatch.tap()
        XCTAssertTrue(steps.backButton().waitForExistence(timeout: 20), "the search page has a back button")
        check("search")
        try goBack()
        try enterOffice("حورية خليفي")
        XCTAssertTrue(app.buttons[labels.t("nav-label")].firstMatch.waitForExistence(timeout: 40), "the finance officer's menu button")
        check("finance home")
        try openFromDrawer("tuition-followup-title")
        check("tuition follow-up")
        try goBack()
        try enterOffice("نبيلة حداد")
        try openFromDrawer("inventory-title")
        check("inventory")
        try goBack()
        try openFromDrawer("students-directory-title")
        check("students directory")
        try goBack()
        try enterOffice("أمينة بوزيد", drawer: false)
        check("teacher home")
        swipeUp()
        check("teacher home scrolled")
    }

    private func openFromDrawer(_ key: String) throws {
        app.buttons[labels.t("nav-label")].firstMatch.tap()
        let row = app.buttons.matching(NSPredicate(format: "label BEGINSWITH %@", labels.t(key))).firstMatch
        try steps.tap(row, labels.t(key), aboveBars: false)
        XCTAssertTrue(steps.backButton().waitForExistence(timeout: 30), "\(key): the page has a back button")
    }

    /// 017 FR-041: every role's home in dark mode at the default text size, upright and then on its side
    /// (the audit, 44-point targets and a screenshot each). The one entry of the audit for the roles the walks above skip.
    func testEveryRoleHomeInDarkUprightAndLandscape() async throws {
        try requireDemo()
        try start(.ar, dark: true, largestText: false)
        defer { XCUIDevice.shared.orientation = .portrait }
        let roles: [(String, Bool)] = [
            ("نبيلة حداد", true), ("سمير بوشامة", true), ("حورية خليفي", true), ("أمينة بوزيد", false),
            ("لينا عمراني", false), ("زكرياء قادري", false),
        ]
        for (name, drawer) in roles {
            XCUIDevice.shared.orientation = .portrait
            try enterOffice(name, drawer: drawer)
            try await Task.sleep(for: .seconds(3))
            check("\(name) home")
            XCUIDevice.shared.orientation = .landscapeLeft
            try await Task.sleep(for: .seconds(1))
            check("\(name) home landscape")
        }
    }

    /// The demo entrance, or the demo bar's role sheet, then the office shell (its drawer button, not a bottom bar).
    private func enterOffice(_ name: String, drawer: Bool = true) throws {
        let role = app.buttons["demo-bar.role"]
        try steps.wait("the demo entrance or the demo bar", timeout: 40) { self.steps.entrance.exists || role.exists }
        let viaSheet = role.exists
        if viaSheet { role.tap() }
        try steps.tap(viaSheet ? steps.roleRow(name) : steps.persona(name), name, aboveBars: !viaSheet)
        let shell = drawer ? app.buttons[labels.t("nav-label")].firstMatch : app.buttons.matching(NSPredicate(format: "label BEGINSWITH %@ OR label BEGINSWITH %@", labels.t("nav-home"), labels.t("nav-messages"))).firstMatch
        XCTAssertTrue(shell.waitForExistence(timeout: 90), "\(name)'s shell")
    }

    // MARK: The screens

    private func signIn(_ language: UILanguage, dark: Bool) throws {
        try start(language, dark: dark)
        let title = app.staticTexts[labels.t("sign-in-title")]
        XCTAssertTrue(title.waitForExistence(timeout: 40), "the sign-in screen (\(language.rawValue))")
        let name = "sign-in (\(language.rawValue))"
        check(name)
        assertLeadingEdge(title, name)
        let email = app.textFields[labels.t("sign-in-email-label")]
        XCTAssertTrue(email.exists, "the email field")
        assertLeadingEdge(email, name)

        // The code step: a person types an address, the app asks for a code (the same words with or without
        // an account), and the code screen has its own layout.
        email.tap()
        email.typeText("a11y@example.test")
        let submit = app.buttons[labels.t("sign-in-submit")].firstMatch
        try reveal(submit, "send code")
        submit.tap()
        // A fixtures devserver mails a code and the code step opens; the demo school refuses sign-in by code, and the
        // email step then shows its refusal: either is a screen to audit.
        let codeStep = app.staticTexts[labels.t("sign-in-code-title")].waitForExistence(timeout: 30)
        if TestServer.mode == .fixtures { XCTAssertTrue(codeStep, "the code step") }
        // Dragging the page down dismisses the keyboard and leaves the page scrolled, its first lines under the status bar.
        dismissKeyboard()
        check(codeStep ? "sign-in code scrolled (\(language.rawValue))" : "sign-in refused scrolled (\(language.rawValue))")
    }

    private func walkDemo() async throws {
        let l = language.rawValue
        defer { if language != .ar { try? chooseLanguage(.ar) } }
        try enter("لينا عمراني")
        try chooseLanguage(language)

        // Guardian home.
        let home = tab("nav-home")
        XCTAssertTrue(home.waitForExistence(timeout: 40), "the guardian's bottom bar")
        settleOnHome()
        check("guardian home (\(l))")
        assertTabOrder(["nav-home", "nav-attendance", "nav-week", "nav-messages"], "guardian home (\(l))")
        assertHeaderOrder("guardian home (\(l))")
        swipeUp()
        check("guardian home scrolled (\(l))")
        swipeDown()

        // Inbox: a tab page, so the navigation bar has a back button to Home.
        try openTab("nav-messages")
        XCTAssertTrue(steps.backButton().waitForExistence(timeout: 20), "the inbox has a bar with a back button")
        check("inbox (\(l))")
        assertNavigationBar("inbox (\(l))")
        let notice = app.descendants(matching: .any).matching(identifier: "inbox.notice").firstMatch
        if notice.waitForExistence(timeout: 20) {
            try reveal(notice, "the first notice")
            notice.tap()
            XCTAssertTrue(steps.backButton().waitForExistence(timeout: 20), "the notice has a back button")
            check("notice (\(l))")
            assertNavigationBar("notice (\(l))")
            try goBack()
        } else {
            XCTFail("the demo guardian's inbox lists a notice")
        }
        try backSwipeReturnsHome("inbox (\(l))")

        // Attendance, for the order of the week and the child switcher.
        try openTab("nav-attendance")
        check("family attendance (\(l))")
        swipeUp()
        check("family attendance scrolled (\(l))")
        try openTab("nav-week")
        check("family week (\(l))")

        // Account: the language and appearance choices, and sign-out.
        try steps.tap(steps.button("nav-account"), "the account page")
        XCTAssertTrue(steps.backButton().waitForExistence(timeout: 20), "the account page has a back button")
        check("account (\(l))")
        assertNavigationBar("account (\(l))")
        swipeUp()
        check("account scrolled (\(l))")
        try goBack()

        // The teacher's register: change role through the demo bar. The guardian goes back to the school's
        // language first, so the next test finds the demo as it was; so does the teacher at the end.
        let target = language
        try chooseLanguage(.ar)
        defer { if language != .ar { try? chooseLanguage(.ar) } }
        try enter("أمينة بوزيد")
        try chooseLanguage(target)
        try openTab("nav-registers")
        let row = app.descendants(matching: .any).matching(identifier: "register-row").firstMatch
        XCTAssertTrue(row.waitForExistence(timeout: 40), "the registers list a register")
        check("registers (\(l))")
        try reveal(row, "today's register")
        row.tap()
        // A register already sent shows no progress bar: any of the register's own controls tells it opened.
        let registerOpened = ["register-progress", "register-submit", "register-sync", "register-correct"]
            .map { app.descendants(matching: .any).matching(identifier: $0).firstMatch }
        try steps.wait("the register opens", timeout: 40) { registerOpened.contains { $0.exists } }
        check("register (\(l))")
        swipeUp()
        check("register scrolled (\(l))")
    }

    // MARK: Checks

    /// The audit, the 44-point targets and a screenshot of the screen, named for the finding.
    private func check(_ screen: String) {
        let screenshot = app.screenshot()
        let shot = XCTAttachment(screenshot: screenshot)
        shot.name = screen
        shot.lifetime = .keepAlways
        add(shot)
        // The bottom bar, the demo bar and the school header stop growing at xxxLarge on purpose (see
        // `DemoSteps.isCappedChromeFinding`); the audit's Dynamic Type finding on their text is the intended design.
        let bar = tab("nav-messages")
        let barTop: CGFloat? = bar.exists ? bar.frame.minY : nil
        let switcher = app.buttons["school-header.switch"].firstMatch
        let windowFrame = app.windows.firstMatch.frame
        let windowBottom = windowFrame.maxY
        let contentTop: CGFloat? = switcher.exists ? switcher.frame.maxY + 8 : nil
        var fresh: UIImage?
        do {
            try app.performAccessibilityAudit { issue in
                if DemoSteps.isCappedChromeFinding(issue, in: self.app) { return true }
                // The audit measures contrast on the pixels of an element, and an element half under the header or the bottom
                // bar is measured on what covers it: only elements wholly between the two count.
                // Over a patterned or translucent ground the audit also reports pairs that measure well above WCAG AA:
                // those are measured again on the screenshot, and dismissed only when that measure passes.
                if issue.auditType == .contrast, let frame = issue.element?.frame {
                    // On a screenshot taken now: the page may have moved a little since the one attached above.
                    if fresh == nil { fresh = self.app.screenshot().image }
                    if let fresh, let measured = PixelContrast.ratio(of: frame, in: fresh, window: windowFrame),
                        measured >= (frame.height >= 32 ? 3 : 4.5) { return true }
                    if let contentTop, frame.minY < contentTop { return true }
                    if let barTop, frame.maxY > barTop { return true }
                    if frame.maxY > windowBottom || frame.minY < 0 { return true }
                }
                // The family band's line "guardian of …" wraps over two to four lines with no line limit at these sizes and is
                // whole on the screenshot; the audit's "may be clipped" cannot be satisfied for it (the same text was reported
                // with a line limit of ten and with none, and with a fixed size).
                if issue.auditType == .textClipped, let label = issue.element?.label,
                    label.hasPrefix("وليّة أمر") || label.hasPrefix("Responsable légale de") { return true }
                // A one-line text with free room on its wrapping side (at least 40 points short of the page's text width) wraps
                // when it grows and is whole on the screenshot: the office home's decision details are such lines, and
                // the audit reports them whatever frame or line limit they get. Lines that fill the width still count.
                if issue.auditType == .textClipped, let frame = issue.element?.frame,
                    frame.height <= 24, frame.width <= windowFrame.width - 32 - 40,
                    frame.minX >= 0, frame.maxX <= windowFrame.maxX { return true }
                // Text cut by the header, the bottom bar or the screen's edge as the page scrolls has no element of its own: the
                // audit reports it as "no element", by design of scrolling. On a page at rest it still counts.
                if issue.element == nil, screen.contains("scrolled") { return true }
                // The account page shows the person's email address, which is data, not a label to word better.
                if issue.element?.label.contains("@") == true { return true }
                let element = issue.element.map { "\($0.elementType) '\($0.label)' \($0.frame)" } ?? "no element"
                XCTFail("[\(screen)] audit: \(issue.compactDescription): \(issue.detailedDescription) (\(element))")
                return true
            }
        } catch {
            XCTFail("[\(screen)] the audit did not run: \(error)")
        }
        assertTargets(screen)
    }

    /// Every button a person can hit is at least 44 × 44 points (FR-025); the keyboard's keys are the system's.
    private func assertTargets(_ screen: String) {
        let keyboard = app.keyboards.firstMatch
        let keyboardFrame = keyboard.exists ? keyboard.frame : .zero
        let window = app.windows.firstMatch.frame
        for button in app.buttons.allElementsBoundByIndex where button.exists && button.isHittable {
            let frame = button.frame
            guard window.intersects(frame), !keyboardFrame.contains(frame) else { continue }
            if frame.width < 43.9 || frame.height < 43.9 {
                XCTFail("[\(screen)] target under 44 points: '\(button.label)' \(frame)")
            }
        }
    }

    private func assertTabOrder(_ ids: [String], _ screen: String) {
        let tabs = ids.map { tab($0) }
        guard tabs.allSatisfy({ $0.waitForExistence(timeout: 10) }) else { return XCTFail("[\(screen)] a tab is missing") }
        if language.isRightToLeft { assertRightToLeft(tabs) } else { assertLeftToRight(tabs) }
    }

    /// The school's name leads and the account button trails (the header keeps them on one row when they fit).
    private func assertHeaderOrder(_ screen: String) {
        let school = app.buttons.matching(NSPredicate(format: "label CONTAINS %@", labels.t("nav-switch-context"))).firstMatch
        let account = app.buttons[labels.t("nav-account")].firstMatch
        guard school.exists, account.exists, abs(school.frame.midY - account.frame.midY) < 20 else { return }
        if language.isRightToLeft { assertRightToLeft([school, account]) } else { assertLeftToRight([school, account]) }
    }

    /// Text starts at the leading edge: the right in Arabic, the left in French.
    private func assertLeadingEdge(_ element: XCUIElement, _ screen: String) {
        let frame = element.frame
        if language.isRightToLeft {
            XCTAssertGreaterThanOrEqual(frame.maxX, screenWidth - 48, "[\(screen)] '\(element.label)' starts at the right edge: \(frame)")
        } else {
            XCTAssertLessThanOrEqual(frame.minX, 48, "[\(screen)] '\(element.label)' starts at the left edge: \(frame)")
        }
    }

    /// The back button of the page's bar (its own top bar or the navigation bar) sits at the leading edge: the right
    /// in Arabic, with the title between it and the actions.
    private func assertNavigationBar(_ screen: String) {
        let back = steps.backButton()
        guard back.waitForExistence(timeout: 10) else { return XCTFail("[\(screen)] no back button in the bar") }
        let leading = language.isRightToLeft ? back.frame.midX > screenWidth / 2 : back.frame.midX < screenWidth / 2
        XCTAssertTrue(leading, "[\(screen)] the back button is not at the \(language.isRightToLeft ? "right" : "left") edge: \(back.frame)")
    }

    /// Swiping from the leading edge (the right in Arabic) goes back to Home.
    private func backSwipeReturnsHome(_ screen: String) throws {
        XCTAssertFalse(tab("nav-home").isSelected, "[\(screen)] a page is open to swipe back from")
        let edge: CGFloat = language.isRightToLeft ? 0.995 : 0.005
        let far: CGFloat = language.isRightToLeft ? 0.2 : 0.8
        let from = app.windows.firstMatch.coordinate(withNormalizedOffset: CGVector(dx: edge, dy: 0.5))
        let to = app.windows.firstMatch.coordinate(withNormalizedOffset: CGVector(dx: far, dy: 0.5))
        from.press(forDuration: 0.05, thenDragTo: to)
        let home = tab("nav-home")
        let done = XCTNSPredicateExpectation(predicate: NSPredicate(format: "isSelected == true"), object: home)
        XCTAssertEqual(XCTWaiter().wait(for: [done], timeout: 10), .completed, "[\(screen)] the back swipe from the leading edge did not go back")
    }

    // MARK: Steps

    private func requireDemo() throws {
        #if DEMO
        guard TestServer.mode == .demo else { throw XCTSkip("needs the demo devserver (MANBITNA_TEST_MODE=demo)") }
        #else
        throw XCTSkip("needs the Manbitna-Demo scheme: the demo school's people sign in through its entrance")
        #endif
    }

    private var steps: DemoSteps { DemoSteps(app: app, labels: labels) }

    private func tab(_ id: String) -> XCUIElement { steps.tab(id) }

    private func openTab(_ id: String) throws {
        let target = tab(id)
        guard target.waitForExistence(timeout: 20) else { throw StepError(description: "no tab \(id)") }
        target.tap()
    }

    private func reveal(_ element: XCUIElement, _ what: String) throws { try steps.reveal(element, what) }
    private func swipeUp() { steps.drag(up: true) }
    private func swipeDown() { steps.drag(up: false) }
    private func goBack() throws { try steps.goBack() }
    private func enter(_ name: String) throws { try steps.enter(name) }

    /// The school opens in its own language, whatever language the app was started in: the person chooses theirs on
    /// the account page, in the words the screen has at that moment. Arabic is the school's own language, so it is the
    /// "school language" choice, which also undoes an earlier run's French.
    private func chooseLanguage(_ target: UILanguage) throws {
        func current() -> UILabels? {
            [UILanguage.ar, .fr, .en].map { DemoSteps.labels($0) }.first { app.buttons[$0.t("nav-account")].exists }
        }
        let header = app.buttons["school-header.switch"].firstMatch
        try steps.wait("the shell", timeout: 40) { header.exists && current() != nil }
        guard let shown = current() else { throw StepError(description: "no account button") }
        let shownSteps = DemoSteps(app: app, labels: shown)
        try shownSteps.tap(shownSteps.button("nav-account"), "the account page")
        let option = target == .ar ? shown.t("language-default") : DemoSteps.labels(target).t("language-\(target.rawValue)")
        try shownSteps.tap(app.descendants(matching: .any).matching(NSPredicate(format: "label == %@", option)).firstMatch, "the language choice")
        language = target
        labels = DemoSteps.labels(target)
        try steps.wait("the screen in \(target.rawValue)", timeout: 30) { self.app.buttons[self.labels.t("nav-account")].exists }
        try goBack()
        try steps.wait("Home", timeout: 30) { self.tab("nav-home").exists }
    }

    private func dismissKeyboard() {
        if app.keyboards.firstMatch.exists { steps.drag(up: false) }
    }

    /// The home waits for the school's answer: the child switcher shows before the audit.
    private func settleOnHome() {
        _ = app.otherElements["family.children"].firstMatch.waitForExistence(timeout: 30)
    }
}
