import XCTest

/// 017 FR-042 (T080): how fast the app opens on the director's home and how smoothly its longest list scrolls.
/// Numbers go to `specs/017-ios-app/checklists/performance.md`. They need the demo devserver and a simulator or phone
/// of your choice: the file says which one produced them.
@MainActor
final class LaunchTests: ManbitnaUITestCase {
    private let director = "نبيلة حداد"

    /// A copy of the school this phone holds opens straight on the home: cold launch until the menu button answers.
    func testColdLaunchUntilTheHomeIsHittable() throws {
        guard TestServer.mode == .demo else { throw XCTSkip("the demo school needs MANBITNA_TEST_MODE=demo") }
        try launch(AppLaunch(language: .ar))
        let steps = OfficeSteps(app: app)
        steps.enterDemo(as: director)
        measure(metrics: [XCTApplicationLaunchMetric(waitUntilResponsive: true)]) { app.launch() }
    }

    /// Until the home is drawn and its menu button can be tapped.
    func testColdLaunchUntilTheMenuButtonIsHittable() throws {
        guard TestServer.mode == .demo else { throw XCTSkip("the demo school needs MANBITNA_TEST_MODE=demo") }
        try launch(AppLaunch(language: .ar))
        OfficeSteps(app: app).enterDemo(as: director)
        let menu = app.buttons["التنقل الرئيس"]
        measure(metrics: [XCTClockMetric()]) {
            app.terminate()
            app.launch()
            XCTAssertTrue(menu.waitForExistence(timeout: 30) && menu.isHittable, "the home after a cold launch")
        }
    }

    /// The student directory, the school's longest list: a fast flick down and back, hitch time ratio.
    func testStudentDirectoryScrolls() throws {
        guard TestServer.mode == .demo else { throw XCTSkip("the demo school needs MANBITNA_TEST_MODE=demo") }
        try launch(AppLaunch(language: .ar))
        let steps = OfficeSteps(app: app)
        steps.enterDemo(as: director)
        steps.open("الطلاب")
        XCTAssertTrue(app.buttons.matching(identifier: "student-row").firstMatch.waitForExistence(timeout: 40)
            || app.scrollViews.firstMatch.waitForExistence(timeout: 40), "the directory")
        guard #available(iOS 26.0, *) else { throw XCTSkip("the hitch metric needs iOS 26") }
        measure(metrics: [XCTHitchMetric(application: app)]) {
            app.swipeUp(velocity: .fast)
            app.swipeUp(velocity: .fast)
            app.swipeDown(velocity: .fast)
            app.swipeDown(velocity: .fast)
        }
    }
}
