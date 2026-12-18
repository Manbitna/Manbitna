import XCTest

/// V9 (017 quickstart, US4, FR-029, FR-030, SC-008): in the demo school a visitor changes role three times,
/// sends a notice, finds what the school would have sent in the demo mailbox, and starts over. Runs against
/// the demo devserver with the `Manbitna-Demo` scheme (the demo bar exists in that build only), in Arabic.
@MainActor
final class DemoTests: ManbitnaUITestCase {
    private lazy var labels = DemoSteps.labels(.ar)
    private var steps: DemoSteps { DemoSteps(app: app, labels: labels) }

    private let director = "نبيلة حداد"
    private let guardian = "لينا عمراني"
    private let teacher = "أمينة بوزيد"

    /// Changes role through the demo bar and waits for the new role's shell: `marker` shows, `absent` do not.
    private func changeRole(to persona: String, marker: XCUIElement, absent: [XCUIElement]) throws {
        try steps.tap(steps.button("demo-bar-role"), "change role")
        try steps.tap(steps.roleRow(persona), "\(persona) in the role sheet", aboveBars: false)
        try steps.wait("the shell of \(persona)", timeout: 40) { marker.exists && absent.allSatisfy { !$0.exists } }
    }

    /// Back to the page the demo bar sits above, with no navigation bar left to go back from.
    private func backToHome() throws {
        // The office bar is on every page but a register, and returns home in one tap.
        try steps.tap(steps.tab("nav-home"), "the Home tab")
    }

    override func tearDown() async throws {
        guard app != nil else { return }
        steps.signOutIfSignedIn()
    }

    func testChangeRoleSendNoticeFindItInMailboxStartOver() throws {
        guard TestServer.mode == .demo else { throw XCTSkip("V9 needs the demo devserver (MANBITNA_TEST_MODE=demo)") }
        try launch(AppLaunch(language: .ar))
        try steps.enter(director)
        XCTAssertTrue(steps.any("demo-bar-label").exists, "the demo bar says this is the demo school")
        XCTAssertTrue(steps.any("demo-bar-warning").exists, "and not to type real data")

        // Change role three times: each shell is the role's own (033 layouts: a guardian has Attendance and no
        // School tab, a teacher has Registers and School, the director has the week and School).
        try changeRole(to: guardian, marker: steps.tab("nav-attendance"), absent: [steps.tab("nav-registers"), steps.button("nav-school")])
        try changeRole(to: teacher, marker: steps.tab("nav-registers"), absent: [steps.tab("nav-attendance")])
        try changeRole(to: director, marker: steps.tab("nav-timetable"), absent: [steps.tab("nav-registers")])

        // The director sends a notice to every guardian.
        let marker = "V9-\(UUID().uuidString.prefix(8))"
        // 033: the Messages tab is the chat list; the office writes announcements from Home's quick action.
        try steps.tap(app.buttons["home.quick.new_notice"], "the new notice action")
        try steps.tap(steps.button("inbox-drafts"), "drafts")
        try steps.tap(steps.button("inbox-new-draft"), "new draft")
        try steps.tap(steps.any("inbox-all-guardians"), "the audience: every guardian")
        let body = app.descendants(matching: .any).matching(
            NSPredicate(
                format: "(elementType == %d OR elementType == %d) AND label == %@",
                XCUIElement.ElementType.textField.rawValue, XCUIElement.ElementType.textView.rawValue, labels.t("inbox-body")
            )
        ).firstMatch
        try steps.tap(body, "the notice text")
        body.typeText("\(marker) اجتماع الأولياء يوم الخميس")
        // The keyboard no longer hides the buttons below the field: dragging the page dismisses it.
        let preview = steps.button("inbox-preview")
        try steps.wait("the preview is allowed") { preview.isEnabled }
        try steps.tap(preview, "preview")
        try steps.tap(steps.button("inbox-publish"), "publish", timeout: 40)
        try steps.wait("the published notice shows its text", timeout: 40) { self.steps.any(labelContaining: marker).exists }
        try backToHome()

        // What the school would have sent is in the mailbox a few seconds later; nothing was sent.
        try steps.openDemoMenuItem("demo-bar-mailbox")
        XCTAssertTrue(steps.any("demo-mailbox-title").waitForExistence(timeout: 20), "the mailbox page")
        XCTAssertTrue(steps.any("demo-mailbox-intro").exists, "the mailbox says nothing is ever sent")
        let push = steps.any(labelContaining: labels.t("demo-mailbox-kind-inbox-push"))
        let email = steps.any(labelContaining: labels.t("demo-mailbox-kind-inbox-email"))
        try steps.wait("the notice shows in the demo mailbox", timeout: 40) {
            if self.steps.any("demo-mailbox-empty").exists { self.steps.drag(up: false) }
            return push.exists || email.exists
        }
        (push.exists ? push : email).tap()
        XCTAssertTrue(steps.any(labelContaining: "\(labels.t("demo-mailbox-to")): ").waitForExistence(timeout: 10), "the message's recipient")
        try steps.tap(steps.button("action-close"), "close the message")
        try backToHome()

        // Start over: a confirmation, then a fresh copy of the school, on the same role, with an empty mailbox.
        try steps.openDemoMenuItem("demo-bar-start-over")
        XCTAssertTrue(steps.any("demo-start-over-title").waitForExistence(timeout: 10), "the confirmation")
        let confirm = app.buttons.matching(NSPredicate(format: "label == %@", labels.t("demo-start-over-confirm")))
        confirm.element(boundBy: max(0, confirm.count - 1)).tap()
        try steps.wait("the fresh copy opens on the same role", timeout: 40) { self.steps.button("nav-school").exists }
        try steps.openDemoMenuItem("demo-bar-mailbox")
        XCTAssertTrue(steps.any("demo-mailbox-empty").waitForExistence(timeout: 20), "a fresh copy has sent nothing")
        XCTAssertFalse(push.exists || email.exists)
    }
}
