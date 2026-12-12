import XCTest

/// 004 US1 and US2 on a phone (017 T067, T068; parity P32 to P34): a teacher reports an absence, then the
/// director opens the cover desk and that absence. Runs against the demo devserver with the `Manbitna-Demo`
/// scheme, whose build opens on the demo entrance. Reporting twice on one day is refused by the school
/// (`absence_overlaps`), so a second run opens the absence that already exists instead.
@MainActor
final class AbsenceCoverTests: ManbitnaUITestCase {
    private let teacher = "أمينة بوزيد"
    private let director = "نبيلة حداد"

    private func enter(_ name: String) throws {
        let persona = app.buttons.element(matching: NSPredicate(format: "label CONTAINS %@", name))
        XCTAssertTrue(persona.waitForExistence(timeout: 30), "the demo entrance lists \(name): use the Manbitna-Demo scheme")
        persona.tap()
    }

    private func button(_ label: String) -> XCUIElement {
        app.buttons.element(matching: NSPredicate(format: "label == %@", label))
    }

    /// A Home shortcut: its label may carry more than its name.
    private func shortcut(_ name: String) -> XCUIElement {
        app.buttons.element(matching: NSPredicate(format: "label BEGINSWITH %@", name))
    }

    private func text(_ label: String) -> XCUIElement {
        app.descendants(matching: .any).element(matching: NSPredicate(format: "label == %@", label))
    }

    func testTeacherReportsAnAbsenceAndTheDirectorOpensTheCoverDeskAndTheAbsence() throws {
        guard TestServer.mode == .demo else { throw XCTSkip("the demo school needs MANBITNA_TEST_MODE=demo") }
        try launch(AppLaunch(language: .en))
        try enter(teacher)

        // The teacher reports her absence from Home: today, all day (the form's defaults).
        let report = shortcut("Report my absence")
        XCTAssertTrue(report.waitForExistence(timeout: 30), "Report my absence is on the teacher's Home: \(app.buttons.allElementsBoundByIndex.map(\.label).joined(separator: " | "))")
        report.tap()
        let submit = button("Submit report")
        XCTAssertTrue(submit.waitForExistence(timeout: 15))
        XCTAssertTrue(text("Duration").exists)
        submit.tap()
        let detail = text("Absence details")
        let existing = button("Open")
        let reached = XCTNSPredicateExpectation(
            predicate: NSPredicate { _, _ in detail.exists || existing.exists }, object: nil
        )
        XCTAssertEqual(XCTWaiter().wait(for: [reached], timeout: 20), .completed, "the absence is saved, or the existing one is offered")
        if !detail.exists { existing.tap() }
        XCTAssertTrue(detail.waitForExistence(timeout: 15), "her absence opens with its status")
        XCTAssertTrue(text("Affected sessions").waitForExistence(timeout: 15))

        // Switch to the director.
        button("Account").tap()
        let signOut = button("Sign out")
        XCTAssertTrue(signOut.waitForExistence(timeout: 15))
        signOut.tap()
        try enter(director)

        // The cover desk: sessions that need a decision, or the sentence that none does.
        let desk = shortcut("Cover desk")
        XCTAssertTrue(desk.waitForExistence(timeout: 30), "the director's Home links to the cover desk")
        desk.tap()
        XCTAssertTrue(app.navigationBars["Cover desk"].waitForExistence(timeout: 15))
        let empty = text("No sessions need a cover decision on this date.")
        let history = button("Decision history")
        let loaded = XCTNSPredicateExpectation(
            predicate: NSPredicate { _, _ in empty.exists || history.exists }, object: nil
        )
        XCTAssertEqual(XCTWaiter().wait(for: [loaded], timeout: 20), .completed, "the desk shows its sessions or says there are none")
        app.navigationBars.buttons.element(boundBy: 0).tap()

        // The absence in the office list opens with its sessions.
        let absences = shortcut("Teacher absences")
        XCTAssertTrue(absences.waitForExistence(timeout: 15))
        absences.tap()
        let row = app.buttons.element(matching: NSPredicate(format: "label CONTAINS %@", teacher))
        XCTAssertTrue(row.waitForExistence(timeout: 20), "the teacher's absence is listed")
        row.tap()
        XCTAssertTrue(detail.waitForExistence(timeout: 15))
        XCTAssertTrue(text("Affected sessions").waitForExistence(timeout: 15))
    }
}
