import XCTest

/// The teacher's register on a phone (017 T034; quickstart V1, V2, V2b, V3; spec US1, SC-003, FR-010, FR-014,
/// FR-015, research R4). The demo journeys run against the demo devserver with the `Manbitna-Demo` scheme (the
/// default `Demo` plan); the fixture journeys against the fixtures devserver with the `Manbitna` scheme and
/// `-testPlan Fixtures` (see ios/TESTING.md): a teacher of Sidr and one of Nour sign in by one-time code.
///
/// "No connection" is `ConnectionProxy.cut()`: the app talks to the devserver through a forwarder owned by the
/// test, which can be cut and restored while the app runs, so the journeys read as the quickstart does: stop the
/// server, mark and send, kill the app, bring the server back, relaunch. What the school holds is read back from
/// the app after the relaunch, which asks the school for the register again, and compared with the marks entered
/// pupil by pupil.
@MainActor
final class RegisterTests: ManbitnaUITestCase {
    private var steps: RegisterSteps { RegisterSteps(app: app) }
    private var proxy: ConnectionProxy!

    override func tearDown() async throws {
        proxy?.stop()
        try await super.tearDown()
    }

    /// Starts the app against the devserver through the proxy.
    private func launchThroughProxy(revokeSession: Bool = false) throws {
        if proxy == nil {
            proxy = try ConnectionProxy()
            try proxy.start()
        }
        try launch(AppLaunch(connection: .url(proxy.apiURL), language: .ar, revokeSession: revokeSession))
    }

    private func requireDemo() throws {
        guard TestServer.mode == .demo else { throw XCTSkip("needs the demo devserver: MANBITNA_TEST_MODE=demo") }
    }

    private func requireFixtures() throws {
        guard TestServer.mode == .fixtures else {
            throw XCTSkip("needs the fixtures devserver: -testPlan Fixtures with the Manbitna scheme")
        }
    }

    // MARK: Shared steps

    /// Marks everyone present, then changes the first three pupils to the other three marks (turned by
    /// `turn`), so a lost or exchanged mark shows. Returns every pupil as the screen shows it.
    @discardableResult
    private func markEveryone(turn: Int) throws -> [RegisterPupil] {
        let words = try steps.markWords()
        XCTAssertEqual(words.count, 4, "the four marks: \(words)")
        guard words.count == 4 else { return [] }
        let others = Array(words.dropFirst())
        let top = try steps.writablePupils().prefix(3).map(\.name)
        XCTAssertEqual(top.count, 3, "three pupils on the first screen")
        XCTAssertTrue(steps.markRemaining.waitForExistence(timeout: 10), "'mark remaining present'")
        steps.markRemaining.tap()
        var expected: [String: String] = [:]
        for (index, name) in top.enumerated() {
            let word = others[(index + turn) % 3]
            steps.mark(name, as: word)
            expected[name] = word
        }
        let total = steps.counts().total
        let shown = try steps.allWritablePupils(total: total)
        XCTAssertEqual(shown.count, total, "every pupil of the roster is on screen: \(shown.map(\.name))")
        for pupil in shown {
            XCTAssertEqual(pupil.mark, expected[pupil.name] ?? words[0], "\(pupil.name) shows the mark entered")
        }
        XCTAssertEqual(steps.counts().marked, total, "everyone is marked")
        return shown
    }

    /// The register on screen is the school's final one and shows exactly `entered`: one row per pupil, no
    /// pupil twice, none missing, each with the mark entered.
    private func assertSentAndRead(_ entered: [RegisterPupil], _ what: String = "", timeout: TimeInterval = 90) throws {
        let received = steps.finalReceipt
        XCTAssertTrue(received.waitForExistence(timeout: timeout), "\(what) the school's receipt of the final register")
        XCTAssertFalse(steps.submit.exists, "\(what) a sent register cannot be sent again")
        XCTAssertTrue(steps.app.buttons["register-correct"].firstMatch.waitForExistence(timeout: 10), "\(what) read-only with corrections")
        let read = try steps.allReadOnlyPupils(total: entered.count)
        XCTAssertEqual(read.count, entered.count, "\(what) one row per pupil at the school: \(read.map(\.name))")
        XCTAssertEqual(
            read.map { "\($0.name)|\($0.mark)" }.sorted(), entered.map { "\($0.name)|\($0.mark)" }.sorted(),
            "\(what) the school holds exactly the marks entered, none lost, none twice"
        )
        let counts = steps.counts()
        XCTAssertEqual(counts.marked, entered.count, "\(what) the school's marked count")
        XCTAssertEqual(counts.total, entered.count, "\(what) the school's roster size")
    }

    private func sorted(_ pupils: [RegisterPupil]) -> [String] {
        pupils.map { "\($0.name)|\($0.mark)" }.sorted()
    }

    /// Online: opens the first register not started that can be marked, which stays open on screen. The demo
    /// school always has one; a fixture teacher has one on the days the fixtures timetable has a session for
    /// the school, and the test is skipped on the others.
    private func openRegisterOnline(_ school: String? = nil) throws -> RegisterSteps.RegisterKey {
        steps.openRegisters()
        guard let key = steps.openWritableRegister() else {
            if let school { throw XCTSkip("the fixtures timetable has no register to take today in \(school)") }
            throw XCTSkip("no register the demo teacher can mark")
        }
        return key
    }

    /// The connection is lost while the register is open: everyone is marked and the register is sent. The
    /// phone can only say "saved on this phone"; nothing says the school has it.
    private func markAndSendWithoutConnection(turn: Int) throws -> [RegisterPupil] {
        proxy.cut()
        let entered = try markEveryone(turn: turn)
        XCTAssertTrue(steps.submit.isHittable, "the send button is reachable")
        steps.submit.tap()
        XCTAssertTrue(steps.sendFailedLabel.waitForExistence(timeout: 30), "the phone says sending failed and the marks stay saved on it")
        XCTAssertFalse(steps.finalReceipt.exists, "nothing says the school received it")
        return entered
    }

    /// After a kill, still without a connection: the list shows the register as sent from this phone only.
    private func assertListSaysSavedOnPhone(_ key: RegisterSteps.RegisterKey) {
        steps.openRegisters()
        let row = steps.row(key)
        XCTAssertTrue(steps.reveal(row), "the register in the list")
        // The marks are "saved on this phone" whichever of its three sentences the row carries after the restart.
        let saved = ["sync-saved-local", "sync-submitted-local", "sync-failed"].flatMap(steps.l10n.all)
        XCTAssertTrue(saved.contains { row.label.contains($0) }, "saved on this phone survives the kill: '\(row.label)'")
    }

    /// With the connection back: the register goes to the school once and the school holds what was entered.
    private func assertSentOnce(_ key: RegisterSteps.RegisterKey, _ entered: [RegisterPupil], _ what: String = "") throws {
        steps.openRegisters()
        steps.openRegister(key)
        try assertSentAndRead(entered, what)
    }

    /// V1 on any school: the first register not started, everyone marked, sent, and read-only afterwards.
    private func takeRegisterAndSend(school: String? = nil) throws {
        let key = try openRegisterOnline(school)
        let opening = steps.counts()
        XCTAssertEqual(opening.marked, 0, "nothing is marked yet")
        XCTAssertGreaterThan(opening.total, 0, "the register has pupils")
        let entered = try markEveryone(turn: 0)
        XCTAssertEqual(entered.count, opening.total, "every pupil of the roster is on screen")
        XCTAssertTrue(steps.submit.isHittable, "the send button is reachable")
        steps.submit.tap()
        try assertSentAndRead(entered)
        steps.back()
        let row = steps.row(key)
        XCTAssertTrue(steps.revealRow(row), "the register in the list")
        XCTAssertTrue(steps.l10n.all("register-status-submitted").contains { row.label.contains($0) }, "the list says it was sent: '\(row.label)'")
    }

    // MARK: V1

    /// V1 (US1-1, US1-2): the demo teacher marks all and sends; the confirmation time shows, the register is
    /// read-only and its counts match what was entered.
    func testV1DemoTeacherMarksAllAndSends() throws {
        try requireDemo()
        try launch(AppLaunch(language: .ar))
        steps.enterDemoTeacherOnFreshCopy()
        try takeRegisterAndSend()
    }

    /// V1 for a teacher of Sidr (the fixtures devserver): Amina has two registers today.
    func testV1FixturesTeacherOfSidrMarksAllAndSends() async throws {
        try requireFixtures()
        try launch(AppLaunch(language: .ar))
        try await steps.signIn(.amina)
        try takeRegisterAndSend(school: "Sidr")
    }

    /// V1 for a teacher of Nour: Yusuf signs in and sees the registers of Nour only. The fixtures timetable puts
    /// his sessions on the school's teaching days, so on a day with none the list says so; on a teaching day
    /// the full journey runs (the devserver clock decides, not the test).
    func testV1FixturesTeacherOfNourTakesHisRegisters() async throws {
        try requireFixtures()
        try launch(AppLaunch(language: .ar))
        try await steps.signIn(.yusuf)
        let hasRegisters = steps.openRegisters()
        XCTAssertFalse(
            steps.app.buttons.matching(NSPredicate(format: "label CONTAINS %@", "الأولى أ")).firstMatch.exists, "no group of Sidr"
        )
        if hasRegisters {
            try takeRegisterAndSend(school: "Nour")
        } else {
            XCTAssertTrue(steps.emptyList.exists, "an empty list says there is nothing to take")
        }
    }

    // MARK: V2

    /// V2 (US1-3, US1-4, SC-003): the register is marked and sent while the school cannot be reached; the phone
    /// says "saved on this phone" and keeps it through a kill, and once the connection is back the school
    /// receives it once and holds exactly the marks entered. Twenty times, each on a fresh copy of the demo
    /// school, with the marks turned each time, so one lost, doubled or exchanged mark in twenty runs fails.
    func testV2DemoRegisterSentWithoutConnectionIsDeliveredOnceTwentyTimes() throws {
        try requireDemo()
        try launchThroughProxy()
        steps.enterDemoTeacherOnFreshCopy()
        for repetition in 1...20 {
            try XCTContext.runActivity(named: "repetition \(repetition)") { _ in
                if repetition > 1 {
                    steps.back()
                    steps.startOver()
                }
                let key = try openRegisterOnline()
                let entered = try markAndSendWithoutConnection(turn: repetition)
                try launchThroughProxy()
                assertListSaysSavedOnPhone(key)
                try proxy.restore()
                try launchThroughProxy()
                try assertSentOnce(key, entered, "repetition \(repetition):")
            }
        }
    }

    // MARK: V2b

    /// V2b in the demo school (FR-014, research R4): the session expires while a register waits on the phone;
    /// the phone leaves the school for the entrance, and when the teacher enters again the register is sent once.
    func testV2bDemoExpiredSessionKeepsThePendingRegisterAndSendsItOnce() throws {
        try requireDemo()
        try launchThroughProxy()
        steps.enterDemoTeacherOnFreshCopy()
        let key = try openRegisterOnline()
        let entered = try markAndSendWithoutConnection(turn: 1)
        try proxy.restore()
        try launchThroughProxy(revokeSession: true)
        let persona = steps.button(containing: RegisterSteps.teacherName)
        XCTAssertTrue(persona.waitForExistence(timeout: 60), "the expired session leaves the school for the entrance")
        XCTAssertFalse(steps.navRegisters.exists, "the school is closed until the teacher enters again")
        persona.tap()
        try assertSentOnce(key, entered, "after entering again:")
    }

    /// The groups of each fixture school's teacher, which a teacher of the other school must never see.
    private func groups(of person: FixturePerson) -> [String] {
        person.school == "sidr" ? ["الأولى أ", "الثالثة أ"] : ["الفوج الأول"]
    }

    private func schoolName(of person: FixturePerson) -> String {
        person.school == "sidr" ? "Sidr" : "Nour"
    }

    /// Nothing of `owner`'s registers (their groups, an unsent state) shows to the teacher now signed in.
    private func assertNoTrace(of owner: FixturePerson, file: StaticString = #filePath, line: UInt = #line) {
        for group in groups(of: owner) {
            XCTAssertFalse(
                steps.app.buttons.matching(NSPredicate(format: "label CONTAINS %@", group)).firstMatch.exists,
                "no register of \(group) (\(schoolName(of: owner)))", file: file, line: line
            )
        }
        for id in ["sync-saved-local", "sync-submitted-local", "sync-failed", "register-sync-auth"] {
            XCTAssertFalse(steps.staticText(id, .contains).exists, "no unsent state of another teacher: \(id)", file: file, line: line)
        }
    }

    /// V2b in the fixture schools (FR-014, FR-015, research R4): the register of `owner` waits on the phone when
    /// the session expires. `other`, a teacher of the other school, signs in on the same phone and sees nothing
    /// of it, and his sign-in neither sends nor loses it; when `owner` signs in again, it is sent once.
    private func expiredSessionThenAnotherTeacher(owner: FixturePerson, other: FixturePerson, turn: Int) async throws {
        try requireFixtures()
        try launchThroughProxy()
        try await steps.signIn(owner)
        let key = try openRegisterOnline(schoolName(of: owner))
        let entered = try markAndSendWithoutConnection(turn: turn)
        try proxy.restore()
        try launchThroughProxy(revokeSession: true)
        XCTAssertTrue(steps.staticText("android-failure-session").waitForExistence(timeout: 60), "the sign-in screen says the session ended")
        try await steps.signIn(other)
        steps.openRegisters()
        assertNoTrace(of: owner)
        steps.signOutFromAccount()
        try await steps.signIn(owner)
        try assertSentOnce(key, entered, "\(owner.email) signing in again:")
    }

    func testV2bFixturesExpiredSessionPendingRegisterOfNourIsNotSeenByATeacherOfSidr() async throws {
        try await expiredSessionThenAnotherTeacher(owner: .yusuf, other: .amina, turn: 2)
    }

    // MARK: V3

    /// V3 in the demo school (US1-5, FR-010): marks waiting on the phone are deleted with the sign-out, and
    /// the teacher who enters again finds the register as the school has it, with no mark of the first sitting.
    func testV3DemoSignOutDeletesPendingMarks() throws {
        try requireDemo()
        try launchThroughProxy()
        steps.enterDemoTeacherOnFreshCopy()
        let key = try openRegisterOnline()
        proxy.cut()
        try markEveryone(turn: 0)
        steps.signOutDeletingUnsent()
        try proxy.restore()
        try launchThroughProxy()
        steps.enterDemoTeacher()
        steps.openRegisters()
        steps.openRegister(key)
        XCTAssertEqual(steps.counts().marked, 0, "no mark of the first sitting is left")
        XCTAssertFalse(steps.staticText("sync-saved-local", .contains).exists, "nothing waits on the phone")
        XCTAssertFalse(steps.sendFailedLabel.exists, "nothing waits on the phone")
    }

    /// V3 across two schools (US1-5, FR-010): `owner` signs out with marks waiting and deletes them; `other`, a
    /// teacher of the other school, signs in on the same phone and sees none of the pupils, marks or unsent
    /// states; and when `owner` signs in again the register is as the school has it.
    private func signOutThenAnotherTeacher(owner: FixturePerson, other: FixturePerson) async throws {
        try requireFixtures()
        try launchThroughProxy()
        try await steps.signIn(owner)
        let key = try openRegisterOnline(schoolName(of: owner))
        proxy.cut()
        try markEveryone(turn: 0)
        steps.signOutDeletingUnsent()
        try proxy.restore()
        try launchThroughProxy()
        try await steps.signIn(other)
        steps.openRegisters()
        assertNoTrace(of: owner)
        steps.signOutFromAccount()
        try await steps.signIn(owner)
        steps.openRegisters()
        steps.openRegister(key)
        XCTAssertEqual(steps.counts().marked, 0, "none of the deleted marks came back")
    }

    func testV3FixturesTeacherOfSidrSignsOutWithPendingMarksAndATeacherOfNourSeesNoTrace() async throws {
        try await signOutThenAnotherTeacher(owner: .amina, other: .yusuf)
    }

    func testV3FixturesTeacherOfNourSignsOutWithPendingMarksAndATeacherOfSidrSeesNoTrace() async throws {
        try await signOutThenAnotherTeacher(owner: .yusuf, other: .amina)
    }

    // MARK: Order and accessibility (SC-003)

    /// The register screen in Arabic (SC-003): the marks of a pupil read right to left, present first; the back
    /// button and the send button sit on their own sides; and the accessibility audit finds nothing, both while
    /// marking and once the register is sent.
    func testRegisterScreenReadsRightToLeftAndPassesTheAccessibilityAudit() throws {
        try requireDemo()
        try launch(AppLaunch(language: .ar))
        steps.enterDemoTeacherOnFreshCopy()
        _ = try openRegisterOnline()
        let words = try steps.markWords()
        XCTAssertEqual(words.count, 4, "the four marks: \(words)")
        guard let first = try steps.writablePupils().first else { return XCTFail("no pupil on the register") }
        let row = app.otherElements.matching(NSPredicate(format: "label == %@", first.name)).firstMatch
        assertRightToLeft(words.map { row.buttons.matching(NSPredicate(format: "label == %@", $0)).firstMatch })
        assertRightToLeft([steps.button("action-back"), steps.submit])
        assertRightToLeft([steps.staticText("register-section-unmarked"), steps.markRemaining])
        continueAfterFailure = true
        try performAccessibilityAudit(ignoring: { Self.knownDynamicTypeFinding($0) || DemoSteps.measuredContrastPasses($0, in: self.app) || self.isUnderActionBar($0) })
        continueAfterFailure = false
        try markEveryone(turn: 0)
        steps.submit.tap()
        XCTAssertTrue(steps.finalReceipt.waitForExistence(timeout: 60), "the register is sent")
        continueAfterFailure = true
        try performAccessibilityAudit(ignoring: { Self.knownDynamicTypeFinding($0) || DemoSteps.measuredContrastPasses($0, in: self.app) || self.isUnderActionBar($0) })
    }

    /// "Dynamic Type font sizes are partially unsupported" is reported on the texts of this screen as the audit raises
    /// the size: the register's layout reflows from xxxLarge (the four marks go two by two, the send button moves
    /// into the bar's own row) and the demo bar, the school header and the bottom bar stop growing on purpose, so the
    /// audit cannot pair what moved or stayed with what it was. The size itself is checked where there is nothing left
    /// to reflow: `AccessibilityTests` (V10) runs this screen at the largest size and its audit, which leaves out only
    /// the capped chrome, finds nothing. Everything else of the audit still fails here.
    private static func knownDynamicTypeFinding(_ issue: XCUIAccessibilityAuditIssue) -> Bool {
        issue.auditType == .dynamicType && issue.compactDescription.contains("partially unsupported")
    }

    /// A pupil's row scrolled half under the sticky action bar (its "remaining" line and the sync line, with their padding,
    /// sit within 60 points above the sync line) is measured by the audit on the pixels of the bar as well: its contrast
    /// finding is about what covers it, not the row.
    private func isUnderActionBar(_ issue: XCUIAccessibilityAuditIssue) -> Bool {
        let bar = app.descendants(matching: .any)["register-sync"].firstMatch
        guard issue.auditType == .contrast, bar.exists, let frame = issue.element?.frame else { return false }
        return frame.maxY > bar.frame.minY - 60
    }
}
