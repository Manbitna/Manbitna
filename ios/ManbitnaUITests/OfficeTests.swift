import XCTest

/// V6, V7 and V8 of `specs/017-ios-app/quickstart.md` (017 T059; US3, FR-021, FR-022): what the office does
/// on a phone, as the director of the fictional school. They run against the demo devserver with the
/// `Manbitna-Demo` scheme. The text is Arabic: once the school is known its own language replaces the launch
/// language. A visitor's copy of the demo is the same across runs, so no test depends on a state it cannot
/// find again (a pupil already called, an import already applied).
@MainActor
final class OfficeTests: ManbitnaUITestCase {
    private let director = "نبيلة حداد"
    private var steps: OfficeSteps { OfficeSteps(app: app) }

    private func enterAsDirector(environment: [String: String] = [:]) throws {
        guard TestServer.mode == .demo else { throw XCTSkip("the demo school needs MANBITNA_TEST_MODE=demo") }
        try launch(AppLaunch(language: .ar, environment: environment))
        steps.enterDemo(as: director)
    }

    // MARK: V6

    /// V6, invite and audit (US3-1): a person with an email is added and invited from the People page; the
    /// school accepts the invitation and the audit trail, reached from Home, lists it.
    func testV6DirectorInvitesAPersonAndFindsItInTheAuditTrail() throws {
        try enterAsDirector()
        let s = steps

        s.open("الأشخاص")
        XCTAssertTrue(app.navigationBars["الأشخاص"].waitForExistence(timeout: 20), "the People page opens")
        s.tap(s.button("إضافة شخص"), "add a person")
        let suffix = String(UUID().uuidString.prefix(6)).lowercased()
        s.type("Invitee \(suffix)", into: app.textFields["الاسم بالحروف اللاتينية (اختياري)"])
        s.type("invitee-\(suffix)@example.test", into: app.textFields["البريد الإلكتروني"])
        s.tap(s.button("حفظ"), "save the person")
        // The search narrows the list to the new person (earlier runs left theirs in this copy of the school).
        s.type("Invitee \(suffix)", into: app.textFields.firstMatch)
        XCTAssertTrue(s.text(containing: "Invitee \(suffix)").waitForExistence(timeout: 20), "the new person is listed")

        s.tapUsable("إرسال الدعوة")
        XCTAssertTrue(s.text(containing: "دعوة شخص").waitForExistence(timeout: 15), "the invitation form opens")
        XCTAssertTrue(s.text("الدور").exists, "the form asks for the role")
        s.tapUsable("إرسال الدعوة")
        XCTAssertNotNil(
            s.firstToExist([s.text("أُرسلت الدعوة."), s.text(containing: "ستُرسل الدعوة لاحقًا")], timeout: 30),
            "the school accepts the invitation"
        )
        XCTAssertTrue(s.text("الدعوات").waitForExistence(timeout: 15), "the invitation is listed under Invitations")

        s.open("سجلّ التدقيق")
        XCTAssertTrue(app.navigationBars["سجلّ التدقيق"].waitForExistence(timeout: 20), "the audit trail opens")
        // Newest first: the invitation just sent, then the person just added.
        let invited = s.text("إنشاء دعوة")
        let added = s.text("إضافة شخص")
        XCTAssertTrue(invited.waitForExistence(timeout: 20), "the audit trail lists the invitation")
        XCTAssertTrue(added.exists, "the audit trail lists the person added")
        XCTAssertLessThan(invited.frame.minY, added.frame.minY, "the invitation is the newer entry")
    }

    /// V6, change role (US3-1): the roles of a person are reached from the People page, each with its own
    /// page where the role is ended on a date, with a reason, and the person's sessions can be ended too.
    /// The test stops short of ending anything, so the copy of the school stays as it was.
    func testV6DirectorOpensTheRolePageOfAPerson() throws {
        try enterAsDirector()
        let s = steps

        s.open("الأشخاص")
        XCTAssertTrue(app.navigationBars["الأشخاص"].waitForExistence(timeout: 20), "the People page opens")
        s.type("سمير", into: app.textFields.firstMatch)
        s.tap(s.button("إنهاء الدور"), "end role on the person's role")
        XCTAssertTrue(s.text(containing: "سمير").waitForExistence(timeout: 15), "the role page names the person")
        XCTAssertTrue(s.text("إنهاء الدور").waitForExistence(timeout: 15), "the role page offers to end the role")
        XCTAssertTrue(s.reveal(s.button("إنهاء جلسات الشخص")), "the role page offers to end the person's sessions")
    }

    /// V6, cover decision (US3-2): the cover desk opens; from a teacher's absence, a session needing cover
    /// opens its options (assign a substitute, leave it uncovered with a note, cancel it) and its decision
    /// history. The decisions themselves are `AbsenceCoverTests` and the model tests; none is taken here, so a
    /// second run finds the same options.
    func testV6DirectorReachesTheCoverDeskAndTheDecisionOfASession() throws {
        try enterAsDirector()
        let s = steps

        s.open("مكتب التعويض")
        XCTAssertTrue(app.navigationBars["مكتب التعويض"].waitForExistence(timeout: 20), "the cover desk opens")
        XCTAssertNotNil(
            s.firstToExist([s.text("لا توجد حصص تحتاج قرار تعويض في هذا التاريخ."), s.button("قرار التعويض")]),
            "the desk lists sessions to decide, or says that none needs a decision"
        )

        s.open("غيابات المعلّمين")
        func affectedSession() -> XCUIElement {
            app.buttons.element(matching: NSCompoundPredicate(orPredicateWithSubpredicates: [
                "الأولى أ", "الثانية أ", "العربية للمبتدئين",
            ].map { NSPredicate(format: "label CONTAINS %@", $0) })).firstMatch
        }
        s.tap(s.button(containing: "مؤكَّد"), "a confirmed absence")
        s.tap(affectedSession(), "an affected session")
        XCTAssertTrue(app.navigationBars["خيارات التعويض"].waitForExistence(timeout: 20) || s.text("خيارات التعويض").exists, "the cover options open")
        XCTAssertTrue(s.reveal(s.text("تكليف بديل")), "the options offer a substitute")
        XCTAssertTrue(s.reveal(s.text("تركها بلا تغطية")), "the options offer to leave the session uncovered")
        XCTAssertTrue(s.reveal(s.button("إلغاء الحصة لغياب المعلّم")), "the options offer to cancel the session")

        // A reported absence has no decision yet; its session asks to confirm it first (004 FR-042).
        s.open("غيابات المعلّمين")
        s.tap(s.button(containing: "مُبلَّغ"), "a reported absence")
        s.tap(affectedSession(), "an affected session")
        XCTAssertTrue(s.reveal(s.text("هذا الغياب لم يُؤكَّد بعد.")), "the page says that nobody confirmed the absence")
        XCTAssertFalse(s.text("تكليف بديل").exists, "no decision before that")
    }

    /// V6, palette (edge case): the palette chosen in Settings applies at once, without an update of the app
    /// (the school's mark in the header changes colour on this very screen, and the choice is still there
    /// when Settings is reopened), and the first palette is put back afterwards.
    func testV6DirectorChangesThePaletteAndItApplies() throws {
        try enterAsDirector()
        let s = steps
        // The school's mark, top of every page.
        let mark = CGRect(x: 0.88, y: 0.165, width: 0.07, height: 0.03)

        s.open("الإعدادات")
        let palettes = ["السدر", "النور"].map { s.button($0) }
        XCTAssertTrue(s.reveal(palettes[0]), "the palettes are listed")
        let original = palettes.first { $0.isSelected } ?? palettes[0]
        let other = palettes.first { $0.label != original.label }!
        s.tap(s.button(original.label), "the current palette")  // scrolls the tiles into view
        let before = s.averageColor(in: mark)

        s.tap(other, "another palette")
        s.tap(s.button("حفظ"), "save")
        XCTAssertTrue(s.text("تم حفظ الإعدادات.").waitForExistence(timeout: 30), "the school saves the palette")
        // No update, no relaunch: the mark of this very screen has its new colour.
        s.home()
        let after = s.averageColor(in: mark)
        XCTAssertEqual(before.count, 3)
        XCTAssertGreaterThan(
            zip(before, after).map { abs($0 - $1) }.max() ?? 0, 40, "the school's colours changed: \(before) then \(after)"
        )

        // Reopened, the page shows the chosen palette, which is put back.
        s.open("الإعدادات")
        XCTAssertTrue(s.reveal(s.button(other.label)))
        XCTAssertTrue(s.button(other.label).isSelected, "the saved palette is the selected one")
        s.tap(s.button(original.label), "the first palette")
        s.tap(s.button("حفظ"), "save the first palette back")
        XCTAssertTrue(s.text("تم حفظ الإعدادات.").waitForExistence(timeout: 30), "the first palette is saved again")
    }

    // MARK: V7

    /// V7 (US3-3, FR-021): the office opens an absent pupil, sees the guardians to call and starts a call.
    /// The simulator has no dialler: opening the `tel:` link is refused, so what this test can show is the call
    /// sheet, the call attempt started at the school, and the sentence that the dialler is unavailable, with no
    /// question about how the call went (no call, no outcome). The outcome after a real call (the app active
    /// again, the four outcomes, one contact attempt, the unsaved outcome kept) is covered by the unit tests
    /// in `ManbitnaTests/OfficeAttendance/`; the dialler itself opens only on an iPhone.
    func testV7OfficeStartsACallToAnAbsentPupilsGuardianWhereThereIsNoDialler() throws {
        try enterAsDirector()
        let s = steps

        s.open("الطلاب الغائبون اليوم")
        XCTAssertTrue(app.navigationBars["الطلاب الغائبون اليوم"].waitForExistence(timeout: 20), "the absent pupils open")
        let pupil = s.button(containing: "سمية رحماني")
        let none = s.text("لا يوجد طلاب غائبون أو متأخرون اليوم.")
        guard s.firstToExist([pupil, none]) == pupil else {
            throw XCTSkip("no pupil is absent in this copy of the demo school today")
        }
        s.tap(pupil, "the absent pupil")
        XCTAssertTrue(s.text("الاتصال بوليّ الأمر").waitForExistence(timeout: 20), "the call sheet opens")
        XCTAssertTrue(s.text(containing: "سمية رحماني").exists, "the call sheet names the pupil")

        let call = s.button(startingWith: "الاتصال بـ")
        s.tap(call, "call the guardian")
        XCTAssertTrue(
            s.text("لوحة الاتصال غير متاحة على هذا الجهاز.").waitForExistence(timeout: 20),
            "the app says the dialler is unavailable"
        )
        XCTAssertFalse(s.text("نتيجة الاتصال").exists, "no outcome is asked for a call that was not made")
        XCTAssertFalse(s.button("حفظ النتيجة").exists)
    }

    // MARK: V8

    private struct Golden: Decodable {
        struct Row: Decodable {
            struct Student: Decodable {
                let nameAr: String?
                let nameLatin: String?
                enum CodingKeys: String, CodingKey {
                    case nameAr = "name_ar"
                    case nameLatin = "name_latin"
                }
            }
            let student: Student
        }
        let rows: [Row]
    }

    /// The shared roster fixtures, where Android and the web tests read them.
    private static let fixtures = URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent() // ManbitnaUITests
        .deletingLastPathComponent() // ios
        .deletingLastPathComponent() // repository
        .appendingPathComponent("tools/seed/fixtures", isDirectory: true)

    private func cancelImportInProgress() {
        steps.tap(steps.button("إلغاء الاستيراد"), "cancel the import")
        steps.tapInDialog("إلغاء الاستيراد", message: "لم يُنشأ أي سجل. وستُمحى البيانات المرفوعة.")
        XCTAssertTrue(
            steps.text(containing: "أُلغي الاستيراد").waitForExistence(timeout: 30), "the school cancels the import"
        )
    }

    /// V8 (US3-4, FR-022): each shared fixture (CSV, semicolon CSV, Windows-1256 CSV, XLSX) is given to the
    /// import wizard, which reads it on the phone, matches the columns, uploads the rows and shows the school's
    /// preview. All four files show the same rows and the same summary, and each row of
    /// `roster-sample.canonical.json` (the file Android and the web check too) is in the preview. The system
    /// document picker cannot be driven, so the debug and demo builds read the file named by the launch
    /// environment `MANBITNA_UI_IMPORT_FILE` where the picker would hand it over; reading and mapping are
    /// compared row by row, with no school involved, by `ManbitnaTests/Imports/CanonicalRowsParityTests`.
    /// Each batch is cancelled after the preview, so a second run previews the same rows (applying an import
    /// is `ImportWizardModelTests`).
    func testV8SharedRosterFixturesGiveTheSamePreview() throws {
        let golden = try JSONDecoder().decode(Golden.self, from: Data(contentsOf: Self.fixtures.appendingPathComponent("roster-sample.canonical.json")))
        XCTAssertEqual(golden.rows.count, 12)
        var summaries = [String: String]()

        for name in ["roster-sample.csv", "roster-sample-semicolon.csv", "roster-sample-windows-1256.csv", "roster-sample.xlsx"] {
            let path = Self.fixtures.appendingPathComponent(name).path
            try enterAsDirector(environment: ["MANBITNA_UI_IMPORT_FILE": path])
            let s = steps

            s.open("الطلاب")
            s.tap(s.button("استيراد"), "import")
            XCTAssertTrue(s.text("استيراد قائمة الطلاب").waitForExistence(timeout: 20), "the import wizard opens")
            s.tap(s.button(containing: "اختيار ملف"), "choose a file")
            s.tap(s.button("رفع وتحليل"), "upload and analyse, once \(name) is read and its columns matched")
            let summary = s.text(containing: "للمراجعة")
            XCTAssertTrue(summary.waitForExistence(timeout: 60), "\(name) is previewed by the school")
            summaries[name] = summary.label

            for row in golden.rows {
                let names = [row.student.nameAr, row.student.nameLatin].compactMap { $0 }.filter { !$0.isEmpty }
                let found = names.contains { s.text(containing: $0).exists }
                XCTAssertTrue(found, "\(name): the preview lists \(names.joined(separator: " / "))")
            }

            cancelImportInProgress()
        }

        XCTAssertEqual(Set(summaries.values).count, 1, "the four files give one summary: \(summaries)")
    }
}
