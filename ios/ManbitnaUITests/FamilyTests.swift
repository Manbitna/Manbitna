import XCTest

/// V5 (017 quickstart, US2 scenario 4): a guardian of two children switches child and sees attendance and the
/// week of that child only, with the selected child shown on each screen. Runs against the demo devserver:
/// the demo guardian is the mother of two enrolled children. Needs the `Manbitna-Demo` scheme, whose
/// build opens on the demo entrance.
@MainActor
final class FamilyTests: ManbitnaUITestCase {
    private func enterAsGuardian() throws {
        guard TestServer.mode == .demo else { throw XCTSkip("V5 in the demo school needs MANBITNA_TEST_MODE=demo") }
        try launch(AppLaunch(language: .ar))
        let persona = app.buttons.element(matching: NSPredicate(format: "label CONTAINS %@", "لينا عمراني"))
        XCTAssertTrue(persona.waitForExistence(timeout: 30), "the demo entrance lists the guardian: use the Manbitna-Demo scheme")
        persona.tap()
    }

    private func children() -> XCUIElementQuery {
        app.otherElements["family.children"].buttons
    }

    private func waitForLabel(_ element: XCUIElement, _ label: String, file: StaticString = #filePath, line: UInt = #line) {
        let match = NSPredicate(format: "label == %@", label)
        let done = XCTNSPredicateExpectation(predicate: match, object: element)
        XCTAssertEqual(
            XCTWaiter().wait(for: [done], timeout: 15), .completed,
            "expected '\(label)', found '\(element.label)'", file: file, line: line
        )
    }

    func testGuardianOfTwoChildrenSwitchesChildOnAttendanceAndWeek() throws {
        try enterAsGuardian()

        // Attendance: both children are offered, the first is selected and named on the page.
        let attendanceTab = app.buttons["الحضور"]
        XCTAssertTrue(attendanceTab.waitForExistence(timeout: 30), "the guardian's bottom bar")
        attendanceTab.tap()
        XCTAssertTrue(children().firstMatch.waitForExistence(timeout: 15), "the child switcher")
        XCTAssertEqual(children().count, 2)
        let first = children().element(boundBy: 0).label
        let second = children().element(boundBy: 1).label
        XCTAssertNotEqual(first, second)
        XCTAssertTrue(children().element(boundBy: 0).isSelected)
        let attendanceChild = app.otherElements["family.attendance.child"]
        XCTAssertTrue(attendanceChild.waitForExistence(timeout: 15))
        waitForLabel(attendanceChild, first)

        // Switch child: the page is about the second child now, and the first is no longer selected.
        children().element(boundBy: 1).tap()
        waitForLabel(attendanceChild, second)
        XCTAssertTrue(children().element(boundBy: 1).isSelected)
        XCTAssertFalse(children().element(boundBy: 0).isSelected)

        // Week: the choice follows to the other tab, and the week moves.
        app.buttons["الأسبوع"].tap()
        // The band's switcher names the child; the page no longer repeats it.
        XCTAssertTrue(children().element(boundBy: 1).waitForExistence(timeout: 15))
        XCTAssertTrue(children().element(boundBy: 1).isSelected)
        let weekLabel = app.otherElements["family.week.label"]
        XCTAssertTrue(weekLabel.waitForExistence(timeout: 15))
        let thisWeek = weekLabel.label
        app.buttons["الأسبوع التالي"].tap()
        let moved = NSPredicate(format: "label != %@", thisWeek)
        XCTAssertEqual(XCTWaiter().wait(for: [XCTNSPredicateExpectation(predicate: moved, object: weekLabel)], timeout: 10), .completed)
        XCTAssertTrue(app.buttons["الأسبوع الحالي"].exists, "a way back to the current week")

        // Back to the first child on the week: that child is selected, and the attendance tab agrees.
        children().element(boundBy: 0).tap()
        let firstSelected = NSPredicate(format: "isSelected == true")
        XCTAssertEqual(XCTWaiter().wait(for: [XCTNSPredicateExpectation(predicate: firstSelected, object: children().element(boundBy: 0))], timeout: 15), .completed)
        app.buttons["الحضور"].tap()
        waitForLabel(attendanceChild, first)
    }
}
