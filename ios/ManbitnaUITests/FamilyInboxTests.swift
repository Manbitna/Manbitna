import XCTest

/// The family and inbox journeys of the iPhone app (017 quickstart V4, V5, V2c), as a person would do them.
///
/// - V4: the office publishes a notice asking for an acknowledgement, the recipient opens it, then
///   acknowledges it; the office's recipient status shows "opened" after the opening and "acknowledged"
///   after the acknowledgement, never both at once (US2-3, FR-020, 015 FR-026).
/// - V5: a guardian of two children switches child (US2-4). The demo school's version is `FamilyTests`.
/// - V2c: the app is killed with an unsent notice draft and a pending register; both are on the phone again
///   at the next launch (research R14, spec edge case).
///
/// Demo tests run against `ios/scripts/devserver.sh demo` (test plan Demo); the fixtures tests against
/// `devserver.sh fixtures` (test plan Fixtures, `MANBITNA_TEST_MODE=fixtures`). Nour has no guardian who
/// signs in (002 fixtures), so its notice goes to its staff and its V5 has nobody to be.
@MainActor
final class FamilyInboxTests: InboxUITestCase {
    override var language: UILanguage { .ar }

    private let demoDirector = UIActor.demo("نبيلة حداد")
    private let demoGuardian = UIActor.demo("لينا عمراني")
    private let demoTeacher = UIActor.demo("أمينة بوزيد")

    private func requireMode(_ mode: TestServer.Mode) throws {
        guard TestServer.mode == mode else { throw XCTSkip("needs MANBITNA_TEST_MODE=\(mode.rawValue)") }
    }

    // MARK: V4

    /// One run of V4: `office` publishes to `audience`, `recipient` (named `name` in the recipient status) opens and
    /// acknowledges.
    private func noticeOpenedThenAcknowledged(
        office: UIActor, recipient: UIActor, name: String, audience: String
    ) async throws {
        let marker = "V4-\(UUID().uuidString.prefix(8))"
        try await begin(as: office)
        publishNotice(body: "\(marker) parents meeting on Thursday", audience: audience)

        // The recipient opens the notice and leaves without acknowledging.
        try await switchTo(recipient)
        openNotice(marker, office: false)
        let acknowledge = button("inbox-acknowledge")
        expect(acknowledge, "the recipient may acknowledge")
        check(!any("inbox-acknowledged").exists, "reading is not acknowledging")
        goBack()

        // The office sees one opening and no acknowledgement.
        try await switchTo(office)
        openNotice(marker, office: true)
        openRecipientStatus()
        expect(recipientRow(name, "inbox-opened"), "\(name) shown as having opened the notice")
        check(!recipientRow(name, "inbox-acknowledged").exists, "opened is not acknowledged")

        // The recipient acknowledges.
        try await switchTo(recipient)
        openNotice(marker, office: false)
        tap(button("inbox-acknowledge"), "acknowledge")
        expect(any("inbox-acknowledged"), "the acknowledgement is shown")

        // The office now sees the acknowledgement, and the opening is not counted a second time.
        try await switchTo(office)
        openNotice(marker, office: true)
        openRecipientStatus()
        expect(recipientRow(name, "inbox-acknowledged"), "\(name) shown as having acknowledged the notice")
        check(!recipientRow(name, "inbox-opened").exists, "an acknowledged notice is no longer only opened")
    }

    func testV4DemoGuardianOpensThenAcknowledgesTheOfficeNotice() async throws {
        try requireMode(.demo)
        try await noticeOpenedThenAcknowledged(
            office: demoDirector, recipient: demoGuardian, name: "لينا عمراني", audience: "inbox-all-guardians"
        )
    }

    func testV4SidrGuardianOpensThenAcknowledgesTheOfficeNotice() async throws {
        try requireMode(.fixtures)
        try await FixtureDesk.verifyGuardianOfSidr(FixtureDesk.fatimaGuardian)
        try await noticeOpenedThenAcknowledged(
            office: .fixture(.sidrDirector), recipient: .fixture(.fatima), name: "فاطمة بن علي", audience: "inbox-all-guardians"
        )
    }

    func testV4NourStaffMemberOpensThenAcknowledgesTheOfficeNotice() async throws {
        try requireMode(.fixtures)
        try await noticeOpenedThenAcknowledged(
            office: .fixture(.nourDirector), recipient: .fixture(.yusuf, school: "النور"), name: "يوسف مراد",
            audience: "inbox-all-staff"
        )
    }

    // MARK: V5

    func testV5SidrGuardianOfTwoChildrenSwitchesChild() async throws {
        try requireMode(.fixtures)
        try await begin(as: .fixture(.fatima))
        try await switchesChildOnAttendanceAndWeek()
    }

    func testV5NourHasNoGuardianWhoSignsIn() throws {
        try requireMode(.fixtures)
        throw XCTSkip("Nour's fixture guardians have no account (tools/seed/src/students.rs): V5 runs in Sidr and in the demo school")
    }

    private func switchesChildOnAttendanceAndWeek() async throws {
        let children = app.otherElements["family.children"].buttons
        tap(button("nav-attendance"), "the attendance tab")
        expect(children.firstMatch, "the child switcher", timeout: 30)
        // Each child shows an initial and a name: two names, however the buttons are counted.
        let names = app.otherElements["family.children"].staticTexts.allElementsBoundByIndex.map(\.label).filter { $0.count > 1 }
        check(names.count == 2, "a guardian of two children, found \(names)")
        let first = children.element(boundBy: 0).label
        let second = children.element(boundBy: 1).label
        check(first != second, "two different children")
        check(children.element(boundBy: 0).isSelected, "the first child is selected")
        let attendanceChild = app.otherElements["family.attendance.child"]
        waitForLabel(attendanceChild, first)

        children.element(boundBy: 1).tap()
        waitForLabel(attendanceChild, second)
        check(children.element(boundBy: 1).isSelected, "the second child is selected")
        check(!children.element(boundBy: 0).isSelected, "the first child is no longer selected")

        tap(button("nav-week"), "the week tab")
        // The band's switcher names the child; the page no longer repeats it.
        check(children.element(boundBy: 1).isSelected, "the second child stays selected on the week")
        let weekLabel = app.otherElements["family.week.label"]
        expect(weekLabel, "the week label")
        let thisWeek = weekLabel.label
        tap(button("schedule-week-next"), "next week")
        waitUntil("the week moves", timeout: 15) { weekLabel.label != thisWeek }
        check(button("wg-current-week").exists, "a way back to the current week")

        children.element(boundBy: 0).tap()
        waitUntil("the first child is selected on the week", timeout: 20) { children.element(boundBy: 0).isSelected }
        tap(button("nav-attendance"), "the attendance tab")
        waitForLabel(attendanceChild, first)
    }

    private func waitForLabel(_ element: XCUIElement, _ label: String, file: StaticString = #filePath, line: UInt = #line) {
        waitUntil("'\(label)' is shown, found '\(element.label)'", timeout: 20, file: file, line: line) { element.label == label }
    }

    // MARK: V2c

    func testV2cKillWithADirtyNoticeDraftAndAPendingRegisterRestoresBoth() async throws {
        try requireMode(.demo)
        let draft = "V2c-\(UUID().uuidString.prefix(8)) unsent notice"
        try await begin(as: demoTeacher)
        startOverDemo()

        // Online, the teacher opens the register she has to take, so the phone holds its roster. A register of a
        // day gone by is read-only: she takes the first one that still lets her mark.
        func openUntouchedRegister() {
            tap(button("nav-registers"), "the registers tab")
            let rows = app.buttons.matching(identifier: "register-row")
            expect(rows.firstMatch, "the registers", timeout: 40)
            guard !halted else { return }
            // The registers still to do come first (017 FR-040) and the list builds its rows as they scroll into view:
            // try the rows in sight, then scroll a little for the next ones.
            let untouched = rows.matching(labels.predicate("register-status-untouched", "CONTAINS"))
            expect(untouched.firstMatch, "a register not started")
            guard !halted else { return }
            var tried = Set<String>()
            for _ in 0..<6 {
                for index in (0..<untouched.count).reversed() {
                    let row = untouched.element(boundBy: index)
                    guard row.exists, tried.insert(row.label).inserted else { continue }
                    tap(row, "a register not started")
                    if app.buttons["register-mark-remaining"].waitForExistence(timeout: 15) { return }
                    goBack()
                }
                app.swipeUp()
            }
            fail("no register not started lets the teacher mark")
        }
        openUntouchedRegister()
        goBack()

        // Without a connection she marks and submits it, and starts a notice.
        try relaunch(AppLaunch(connection: .none, language: language))
        openUntouchedRegister()
        tap(app.buttons["register-mark-remaining"], "mark remaining present")
        tap(app.buttons["register-submit"], "submit the register")
        let sync = app.descendants(matching: .any)["register-sync"]
        expect(sync, "the register's delivery line")
        waitUntil("the register waits on the phone") { self.labels.matches("sync-submitted-local", sync.label) }
        goBack()

        // 033: Messages opens the chat list; a teacher's announcements are a Home link.
        tap(button("nav-home", prefix: true), "the Home tab")
        tap(button("inbox-title"), "the announcements")
        tap(button("inbox-drafts"), "drafts")
        tap(button("inbox-new-draft"), "new draft")
        let body = field("inbox-body")
        tap(body, "the notice text")
        if !halted { body.typeText(draft) }

        // Kill the app, start it again without a connection: both are back.
        try relaunch(AppLaunch(connection: .none, language: language))
        tap(button("nav-registers"), "the registers tab")
        expect(app.buttons.matching(identifier: "register-row").firstMatch, "the registers", timeout: 40)
        for _ in 0..<4 { app.swipeUp() }
        let pending = app.buttons.matching(identifier: "register-row")
            .matching(labels.predicate("sync-submitted-local", "CONTAINS")).firstMatch
        expect(pending, "the register, still waiting to be sent", timeout: 40)

        // 033: Messages opens the chat list; a teacher's announcements are a Home link.
        tap(button("nav-home", prefix: true), "the Home tab")
        tap(button("inbox-title"), "the announcements")
        tap(button("inbox-drafts"), "drafts")
        tap(button("inbox-new-draft"), "new draft")
        let restored = field("inbox-body")
        expect(restored, "the compose screen")
        waitUntil("the draft text is restored") { (restored.value as? String)?.contains(draft) == true }
    }
}
