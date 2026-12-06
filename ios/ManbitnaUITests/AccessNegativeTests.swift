import XCTest

/// T060 (017; constitution III, FR-010, FR-011, SC-004): what a person may no longer, or may never, see. Each
/// case asks the school directly first (the server refuses), then shows the app in the right state for the same
/// person. Runs in the `Fixtures` test plan against `ios/scripts/devserver.sh fixtures <port>` with the
/// `Manbitna` scheme (the sign-in screen, not the demo entrance).
///
/// What the fixtures lack (an ended cover, an ended membership, a notice whose recipient lost access) is made
/// through the school's own API as an office person before the app part (`AccessSetup`); nothing is written to
/// the database. Ending a membership cannot be undone, so the two cases that do it (Amina's teacher role,
/// Yusuf's Nour role) skip on a devserver where an earlier run already ended it: start it again for a fresh
/// database. The register cases need a Sidr teaching day (Friday and Saturday are Sidr's weekend).
///
/// Not covered here: a sibling's *charges* under another payer. 006 (tuition, charges, payments) is not built,
/// so no charge exists to hide; the case checks the payer split the fixtures hold and the sibling's records.
/// A tapped notification is not driven: a UI test cannot post an APNs notification to the app. Its tap reaches
/// the same route as the alert link (`NotificationRouter` → `LinkRoute.inboxOpen` → `InboxModel.handle`), which
/// the link case drives.
@MainActor
final class AccessNegativeTests: ManbitnaUITestCase {
    private let labels = AccessLabels()

    override func setUp() async throws {
        try await super.setUp()
        guard TestServer.mode == .fixtures else {
            throw XCTSkip("the access tests need the fixtures devserver and the Fixtures test plan (MANBITNA_TEST_MODE=fixtures)")
        }
    }

    // MARK: - A guardian and children who are not theirs

    /// كريم is the father and payer of أمين. أمين's half-sister ليلى is فاطمة's child (فاطمة pays for her), and
    /// سلمى is another family's: كريم reaches neither, at the school or on the phone.
    func testGuardianSeesNothingOfAnUnrelatedChildNorOfASiblingUnderAnotherPayer() async throws {
        let karim = try await DevPerson.signIn(AccessFixtures.karim)
        let m = try XCTUnwrap(karim.memberships.first { $0.role == "guardian" }?.id, "كريم's guardian role")
        let children = try await karim.get("m/\(m)/children")
        XCTAssertEqual(children.status, 200)
        XCTAssertEqual(children.array.compactMap { $0["student_id"] as? String }, [AccessFixtures.studentAmine], "كريم's children: أمين only")
        for (who, student) in [
            ("the half-sister ليلى, under another payer", AccessFixtures.studentLeila),
            ("the unrelated child سلمى", AccessFixtures.studentSalma),
            ("a child of Nour", AccessFixtures.studentNourFirst),
        ] {
            for path in ["children/\(student)", "children/\(student)/attendance"] {
                let answer = try await karim.get("m/\(m)/\(path)")
                XCTAssertTrue([403, 404].contains(answer.status), "\(who): GET \(path) answered \(answer.status) \(answer.text.prefix(200))")
            }
        }
        // The payer split the fixtures hold: فاطمة is أمين's guardian but not his payer, and ليلى's payer.
        let fatima = try await DevPerson.signIn(AccessFixtures.fatima)
        let fm = try XCTUnwrap(fatima.memberships.first { $0.role == "guardian" }?.id)
        let payer = Dictionary(
            try await fatima.get("m/\(fm)/children").array.compactMap { row in
                (row["student_id"] as? String).map { ($0, row["is_payer"] as? Bool) }
            }, uniquingKeysWith: { first, _ in first }
        )
        XCTAssertEqual(payer[AccessFixtures.studentAmine], false)
        XCTAssertEqual(payer[AccessFixtures.studentLeila], true)

        try startSignedOut()
        try await signIn(AccessFixtures.karim)
        XCTAssertFalse(app.otherElements["family.children"].exists, "one child: no child switcher")
        assertNobodyElse()
        tap(tab("nav-attendance"), "the Attendance tab")
        let child = app.staticTexts["family.attendance.child"]
        XCTAssertTrue(child.waitForExistence(timeout: 30), "the attendance page names its child")
        waitForLabel(child, AccessFixtures.nameAmine)
        assertNobodyElse()
        tap(tab("nav-week"), "the Week tab")
        let weekChild = app.staticTexts["family.week.child"]
        XCTAssertTrue(weekChild.waitForExistence(timeout: 30))
        waitForLabel(weekChild, AccessFixtures.nameAmine)
        assertNobodyElse()
    }

    /// خديجة, أمين's grandmother, still holds a guardian membership but her link to him ended last month.
    func testGuardianWhoseLinkEndedSeesNothingOfTheChild() async throws {
        let khadija = try await DevPerson.signIn(AccessFixtures.khadija)
        let m = try XCTUnwrap(khadija.memberships.first { $0.role == "guardian" }?.id, "خديجة's guardian role")
        let children = try await khadija.get("m/\(m)/children")
        XCTAssertEqual(children.status, 200)
        XCTAssertTrue(children.array.isEmpty, "no child once the link ended: \(children.text.prefix(200))")
        for path in ["children/\(AccessFixtures.studentAmine)", "children/\(AccessFixtures.studentAmine)/attendance"] {
            let answer = try await khadija.get("m/\(m)/\(path)")
            XCTAssertTrue([403, 404].contains(answer.status), "GET \(path) answered \(answer.status) \(answer.text.prefix(200))")
        }

        try startSignedOut()
        try await signIn(AccessFixtures.khadija)
        assertNoneNamed(AccessFixtures.nameAmine, "the grandparent's home")
        let attendance = tab("nav-attendance")
        if attendance.waitForExistence(timeout: 5) {
            attendance.tap()
            assertNoneNamed(AccessFixtures.nameAmine, "the grandparent's attendance page")
        }
    }

    // MARK: - One school, one tenant

    /// Sidr's director and Nour's director each reach nothing of the other school, by any id.
    func testPersonOfSidrSeesNothingOfNour() async throws {
        let sidr = try await DevPerson.signIn(AccessFixtures.sidrDirector)
        XCTAssertEqual(sidr.memberships.map(\.schoolSlug), ["sidr"])
        let s = AccessFixtures.sidrDirectorMembership
        for (what, path) in [
            ("Nour's director's role", "m/\(AccessFixtures.nourDirectorMembership)/context"),
            ("Nour's teacher's role", "m/\(AccessFixtures.yusufNourMembership)/home"),
            ("a Nour pupil through Sidr", "m/\(s)/students/\(AccessFixtures.studentNourFirst)"),
            ("a Nour pupil's attendance through Sidr", "m/\(s)/students/\(AccessFixtures.studentNourFirst)/attendance"),
        ] {
            let answer = try await sidr.get(path)
            XCTAssertTrue([403, 404].contains(answer.status), "\(what): GET \(path) answered \(answer.status) \(answer.text.prefix(200))")
        }
        let staff = try await sidr.get("m/\(s)/staff")
        XCTAssertEqual(staff.status, 200)
        XCTAssertFalse(staff.text.contains("0000000b0031"), "Sidr's staff list holds Nour's teacher")
        XCTAssertFalse(staff.text.contains(AccessFixtures.nourName), "Sidr's staff list names Nour")

        let nour = try await DevPerson.signIn(AccessFixtures.nourDirector)
        let back = try await nour.get("m/\(AccessFixtures.nourDirectorMembership)/students/\(AccessFixtures.studentAmine)")
        XCTAssertTrue([403, 404].contains(back.status), "a Sidr pupil through Nour answered \(back.status)")

        try startSignedOut()
        try await signIn(AccessFixtures.sidrDirector)
        XCTAssertFalse(any("choose-title").exists, "one school, one role: no chooser")
        assertNoneNamed(AccessFixtures.nourName, "Sidr's director's Home")
        tap(accountTab, "the account page")
        assertNoneNamed(AccessFixtures.nourName, "Sidr's director's account page")
    }

    // MARK: - An ended cover

    /// خالد covers هالة's register today; the office then removes him before he sent anything. The school stops
    /// answering him at once, the register he had open can no longer be sent and leaves the phone when he says
    /// so, and his list (online and saved) no longer holds it.
    func testSubstituteWhoseCoverEndedLosesTheRegister() async throws {
        let office = try await DevPerson.signIn(AccessFixtures.sidrDirector)
        guard let cover = try await AccessSetup.coverHalaWithKhaled(office: office) else {
            throw XCTSkip("هالة has no session today at Sidr (Friday and Saturday are its weekend)")
        }
        let khaled = try await DevPerson.signIn(AccessFixtures.khaled)
        let m = try XCTUnwrap(khaled.memberships.first { $0.role == "teacher" }?.id, "خالد's teacher role")
        let before = try await khaled.get("m/\(m)/sessions/\(cover.sessionId)/register")
        XCTAssertEqual(before.status, 200, "while covering, خالد opens the register: \(before.text.prefix(200))")

        try startSignedOut()
        try await signIn(AccessFixtures.khaled)
        tap(tab("nav-registers"), "the Registers tab")
        let row = registerRow(cover.groupLabel)
        tap(row, "the covered register «\(cover.groupLabel)»", timeout: 40)
        XCTAssertTrue(app.descendants(matching: .any)["register-progress"].waitForExistence(timeout: 30), "the covered register opens")

        try await AccessSetup.endCover(cover, office: office)
        let after = try await khaled.get("m/\(m)/sessions/\(cover.sessionId)/register")
        XCTAssertEqual(after.status, 403, "after the cover ended: \(after.text.prefix(200))")
        XCTAssertEqual(after.code, "cover_access_ended")
        let day = AccessSetup.today(in: "Africa/Algiers")
        let mine = try await khaled.get("m/\(m)/registers/mine?from=\(day)")
        XCTAssertFalse(mine.text.contains(cover.sessionId), "خالد's registers still list the covered session")

        // Marks taken now cannot reach the school: the register says so and offers to delete them.
        tap(app.buttons["register-mark-remaining"].firstMatch, "mark remaining present")
        let ended = any("android-register-role-ended")
        XCTAssertTrue(ended.waitForExistence(timeout: 60), "the register says it can no longer be sent")
        tap(button("register-discard-pending"), "discard unsent marks")
        waitUntil("the roster leaves the screen", timeout: 30) { !self.app.descendants(matching: .any)["register-progress"].exists }
        XCTAssertFalse(app.buttons["register-mark-remaining"].exists, "no marking once the cover ended")

        // A fresh start: neither the list from the school nor the one saved on the phone holds it.
        try relaunch(AppLaunch(language: .ar))
        tap(tab("nav-registers"), "the Registers tab", timeout: 60)
        waitForRegisterList()
        XCTAssertFalse(registerRow(cover.groupLabel).exists, "the ended cover is still listed")
        try relaunch(AppLaunch(connection: .none, language: .ar))
        tap(tab("nav-registers"), "the Registers tab offline", timeout: 60)
        waitForRegisterList()
        XCTAssertFalse(registerRow(cover.groupLabel).exists, "the saved list still holds the ended cover")
    }

    // MARK: - An ended membership

    /// أمينة marks a register without a connection; the office then ends her teacher role (she stays a guardian).
    /// The teacher pages are gone, the school refuses the role, and the unsent marks are named at sign-out with
    /// the choice to send or delete them.
    func testEndedMembershipLosesItsPagesAndAsksAboutUnsentMarks() async throws {
        let amina = try await DevPerson.signIn(AccessFixtures.amina)
        guard try await amina.heldMemberships().contains(AccessFixtures.aminaTeacherMembership) else {
            throw XCTSkip("أمينة's teacher role was ended by an earlier run: start the fixtures devserver again")
        }
        let t = AccessFixtures.aminaTeacherMembership
        let day = AccessSetup.today(in: "Africa/Algiers")
        let due = try await amina.get("m/\(t)/registers/mine?from=\(day)")
        guard (due.object["items"] as? [[String: Any]])?.isEmpty == false else {
            throw XCTSkip("أمينة has no register today at Sidr (Friday and Saturday are its weekend)")
        }

        try startSignedOut()
        try await signIn(AccessFixtures.amina, choosing: "المعلّم")
        tap(tab("nav-registers"), "the Registers tab")
        let row = app.buttons.matching(identifier: "register-row").firstMatch
        tap(row, "today's register", timeout: 40)
        XCTAssertTrue(app.descendants(matching: .any)["register-progress"].waitForExistence(timeout: 30))

        // No connection: the register opens from the phone and the marks stay there.
        try relaunch(AppLaunch(connection: .none, language: .ar))
        tap(tab("nav-registers"), "the Registers tab offline", timeout: 60)
        tap(app.buttons.matching(identifier: "register-row").firstMatch, "today's register offline", timeout: 40)
        tap(app.buttons["register-mark-remaining"].firstMatch, "mark remaining present")
        XCTAssertTrue(any("offline-banner").waitForExistence(timeout: 20), "the register says it is the copy on this phone")

        let office = try await DevPerson.signIn(AccessFixtures.sidrDirector)
        try await AccessSetup.endMembership(t, office: office, officeMembership: AccessFixtures.sidrDirectorMembership)
        for path in ["m/\(t)/context", "m/\(t)/registers/mine?from=\(day)"] {
            let answer = try await amina.get(path)
            XCTAssertEqual(answer.status, 403, "the ended teacher role: GET \(path) answered \(answer.status) \(answer.text.prefix(200))")
        }
        let guardian = try await amina.get("m/\(AccessFixtures.aminaGuardianMembership)/children")
        XCTAssertEqual(guardian.status, 200, "her guardian role stays")

        // The connection is back: the app lands on the role she still holds, without the teacher pages.
        try relaunch(AppLaunch(language: .ar))
        XCTAssertTrue(accountTab.waitForExistence(timeout: 60), "the app opens on her remaining role")
        XCTAssertTrue(
            contains("سلمى").waitForExistence(timeout: 30),
            "the guardian Home of سلمى"
        )
        XCTAssertFalse(tab("nav-registers").exists, "the Registers tab of the ended role is still shown")

        // Signing out names the unsent register and asks: send, or delete them.
        tap(accountTab, "the account page")
        tap(button("action-sign-out"), "sign out")
        XCTAssertTrue(any("offline-signout-title").waitForExistence(timeout: 20), "the sign-out asks about the unsent marks")
        let send = button("action-send")
        let discard = button("offline-signout-confirm")
        XCTAssertTrue(send.exists && discard.exists, "send and delete are offered")
        send.tap()
        XCTAssertTrue(any("sync-failed").waitForExistence(timeout: 60), "the school refuses them: still unsent")
        XCTAssertFalse(emailField.exists, "a refused send does not sign out")
        tap(discard, "delete them and sign out")
        XCTAssertTrue(emailField.waitForExistence(timeout: 30), "signed out")
    }

    // MARK: - An alert whose access ended

    /// Nour's office sends يوسف a notice; its alert link opens it while he teaches at Nour. Once the office ends
    /// that role (he stays at Sidr), the same link, opened in the running app and after a fresh start, shows
    /// "no longer available" and never the notice.
    func testInboxLinkToContentWhoseAccessEndedIsNoLongerAvailable() async throws {
        let yusuf = try await DevPerson.signIn(AccessFixtures.yusuf)
        guard try await yusuf.heldMemberships().contains(AccessFixtures.yusufNourMembership) else {
            throw XCTSkip("يوسف's Nour role was ended by an earlier run: start the fixtures devserver again")
        }
        let office = try await DevPerson.signIn(AccessFixtures.nourDirector)
        let body = "إعلان اختبار الوصول \(UUID().uuidString.prefix(6))"
        let locator = try await AccessSetup.publishStaffNotice(
            body, to: AccessFixtures.yusufNourMembership, office: office, officeMembership: AccessFixtures.nourDirectorMembership
        )
        let link = try XCTUnwrap(AccessSetup.inboxLink(locator))
        let resolved = try await yusuf.get("inbox/links/\(locator)")
        XCTAssertEqual(resolved.status, 200, "the link resolves while he holds the role: \(resolved.text.prefix(200))")

        try startSignedOut()
        try await signIn(AccessFixtures.yusuf, choosing: "السدر")
        app.open(link)
        // Sidr is open: the app asks before switching to the alert's school and role.
        tap(button("inbox-alert-open"), "open in the alert's school", timeout: 30)
        XCTAssertTrue(contains(body).waitForExistence(timeout: 40), "the notice opens while he holds the role")

        try await AccessSetup.endMembership(
            AccessFixtures.yusufNourMembership, office: office, officeMembership: AccessFixtures.nourDirectorMembership
        )
        let refused = try await yusuf.get("inbox/links/\(locator)")
        XCTAssertEqual(refused.status, 403, "the link after the role ended: \(refused.text.prefix(200))")
        let notice = try await yusuf.get("m/\(AccessFixtures.yusufNourMembership)/inbox/notices")
        XCTAssertEqual(notice.status, 403, "the ended role's inbox: \(notice.text.prefix(200))")

        app.open(link)
        XCTAssertTrue(any("inbox-no-longer-available").waitForExistence(timeout: 40), "the running app says no longer available")
        tap(button("action-close"), "close")

        try relaunch(AppLaunch(language: .ar))
        XCTAssertTrue(accountTab.waitForExistence(timeout: 60), "the app opens on the role he still holds")
        app.open(link)
        XCTAssertTrue(any("inbox-no-longer-available").waitForExistence(timeout: 40), "after a fresh start too")
        XCTAssertFalse(contains(body).exists, "the notice must not show")
    }

    // MARK: - Steps

    private var emailField: XCUIElement { app.textFields.matching(labels.label("sign-in-email-label")).firstMatch }
    private var accountTab: XCUIElement { app.buttons.matching(labels.label("nav-account")).firstMatch }

    private func any(_ id: String) -> XCUIElement {
        app.descendants(matching: .any).matching(labels.label(id)).firstMatch
    }

    private func button(_ id: String) -> XCUIElement { app.buttons.matching(labels.label(id)).firstMatch }

    /// A bottom-bar tab: its label may carry a count.
    private func tab(_ id: String) -> XCUIElement { app.buttons.matching(labels.prefix(id)).firstMatch }

    private func contains(_ text: String) -> XCUIElement {
        app.descendants(matching: .any).matching(NSPredicate(format: "label CONTAINS %@", text)).firstMatch
    }

    private func registerRow(_ group: String) -> XCUIElement {
        app.buttons.matching(identifier: "register-row").matching(NSPredicate(format: "label CONTAINS %@", group)).firstMatch
    }

    /// The list, its empty state, or (offline, with no saved list) the retry.
    private func waitForRegisterList() {
        let rows = app.buttons.matching(identifier: "register-row").firstMatch
        let empty = any("register-empty")
        let retry = button("sync-retry")
        waitUntil("the register list", timeout: 40) { rows.exists || empty.exists || retry.exists }
    }

    /// Starts the app on the sign-in screen, signing out whoever this phone held (deleting their unsent marks).
    private func startSignedOut(_ launch: AppLaunch = AppLaunch(language: .ar)) throws {
        try self.launch(launch)
        let chooser = any("choose-title")
        waitUntil("the sign-in screen, a school or the chooser", timeout: 60) {
            self.emailField.exists || self.accountTab.exists || chooser.exists
        }
        if !emailField.exists {
            if accountTab.exists { tap(accountTab, "the account page") }
            tap(button("action-sign-out"), "sign out")
            let discard = button("offline-signout-confirm")
            waitUntil("signed out", timeout: 30) { self.emailField.exists || discard.exists }
            if discard.exists { discard.tap() }
        }
        XCTAssertTrue(emailField.waitForExistence(timeout: 30), "the sign-in screen")
    }

    /// Types the email and the code from the dev mailer; with several roles picks the chooser row whose label
    /// contains `role`.
    private func signIn(_ email: String, choosing role: String? = nil) async throws {
        let before = try await DevOutbox.count(to: email)
        emailField.tap()
        emailField.typeText(email)
        tap(button("sign-in-submit"), "send the code")
        let code: String
        do {
            code = try await DevOutbox.code(to: email, after: before)
        } catch {
            print("ACCESS-TREE no code for \(email):\n\(app.debugDescription)")
            throw error
        }
        let field = app.textFields.matching(labels.label("sign-in-code-label")).firstMatch
        XCTAssertTrue(field.waitForExistence(timeout: 20), "the code field")
        field.tap()
        field.typeText(code)
        let chooser = any("choose-title")
        waitUntil("signed in", timeout: 60) { self.accountTab.exists || chooser.exists }
        if chooser.exists {
            let role = try XCTUnwrap(role, "\(email) holds several roles: name the one to open")
            tap(app.buttons.matching(NSPredicate(format: "label CONTAINS %@", role)).firstMatch, "the role «\(role)»")
        }
        XCTAssertTrue(accountTab.waitForExistence(timeout: 60), "\(email)'s school pages")
    }

    /// Nothing on screen names ليلى or سلمى.
    private func assertNobodyElse(file: StaticString = #filePath, line: UInt = #line) {
        assertNoneNamed(AccessFixtures.nameLeila, "كريم's pages", file: file, line: line)
        assertNoneNamed(AccessFixtures.nameSalma, "كريم's pages", file: file, line: line)
    }

    private func assertNoneNamed(_ text: String, _ where_: String, file: StaticString = #filePath, line: UInt = #line) {
        let found = app.descendants(matching: .any).matching(NSPredicate(format: "label CONTAINS %@", text))
        XCTAssertEqual(found.count, 0, "\(where_) show «\(text)»", file: file, line: line)
    }

    private func tap(_ element: XCUIElement, _ what: String, timeout: TimeInterval = 20, file: StaticString = #filePath, line: UInt = #line) {
        if !element.waitForExistence(timeout: timeout) { print("ACCESS-TREE missing \(what):\n\(app.debugDescription)") }
        XCTAssertTrue(element.exists, "missing \(what)", file: file, line: line)
        var tries = 0
        while !element.isHittable, tries < 8 {
            app.swipeUp()
            tries += 1
        }
        element.tap()
    }

    private func waitUntil(
        _ what: String, timeout: TimeInterval = 20, file: StaticString = #filePath, line: UInt = #line,
        _ condition: @escaping () -> Bool
    ) {
        let done = XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in condition() }, object: nil)
        let result = XCTWaiter().wait(for: [done], timeout: timeout)
        if result != .completed { print("ACCESS-TREE \(what):\n\(app.debugDescription)") }
        XCTAssertEqual(result, .completed, "timed out: \(what)", file: file, line: line)
    }

    private func waitForLabel(_ element: XCUIElement, _ label: String, file: StaticString = #filePath, line: UInt = #line) {
        let done = XCTNSPredicateExpectation(predicate: NSPredicate(format: "label == %@", label), object: element)
        XCTAssertEqual(XCTWaiter().wait(for: [done], timeout: 20), .completed, "expected «\(label)», found «\(element.label)»", file: file, line: line)
    }
}
