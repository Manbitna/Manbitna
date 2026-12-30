import XCTest

/// 059 US1, US3, US4: a guardian reports today's absence from Home in three taps, losing the connection on the way,
/// finds it on the child's page and cancels it; the office finds the announced pupils from its Home. Runs against the
/// demo devserver with the `Manbitna-Demo` scheme, in Arabic.
@MainActor
final class AbsenceNoticesTests: ManbitnaUITestCase {
    private let director = "نبيلة حداد"
    private var proxy: ConnectionProxy!
    private lazy var labels = DemoSteps.labels(.ar)
    private var steps: DemoSteps { DemoSteps(app: app, labels: labels) }

    override func tearDown() async throws {
        try? proxy?.restore()
        if app != nil { steps.signOutIfSignedIn() }
        proxy?.stop()
        try await super.tearDown()
    }

    private func look(_ name: String) {
        let shot = XCTAttachment(screenshot: app.screenshot())
        shot.name = name
        shot.lifetime = .keepAlways
        add(shot)
    }

    private func start() throws {
        guard TestServer.mode == .demo else { throw XCTSkip("needs the demo devserver: MANBITNA_TEST_MODE=demo") }
        proxy = try ConnectionProxy()
        try proxy.start()
        try launch(AppLaunch(connection: .url(proxy.apiURL), language: .ar))
    }

    func testAGuardianReportsAnAbsenceOnceAndCancelsIt() throws {
        try start()
        try steps.enter("لينا عمراني")
        try steps.tap(app.buttons["absence.report"], "report an absence")
        try steps.tap(steps.button("absence-notice-category-illness"), "the reason", aboveBars: false)
        look("report")
        let send = app.buttons["absence.send"]
        proxy.cut()
        try steps.tap(send, "send", aboveBars: false)
        try steps.wait("the sheet says it was not sent", timeout: 40) { self.steps.any("absence-notice-not-sent").exists }
        look("not sent")
        try proxy.restore()
        try steps.tap(send, "send again", aboveBars: false)
        try steps.wait("the school has it", timeout: 40) { !send.exists }
        look("home")

        try steps.tap(steps.button("android-family-records"), "the children's records")
        try steps.tap(app.descendants(matching: .any)["family.child"].firstMatch, "the first child")
        let cancel = app.buttons["absence.cancel"].firstMatch
        try steps.reveal(cancel, "the report on the child's page")
        XCTAssertTrue(steps.any("absence-notice-category-illness").exists)
        look("child")
        let cards = app.descendants(matching: .any).matching(identifier: "absence.cancel").count
        XCTAssertEqual(cards, 1, "one report")
        try steps.tap(app.buttons["absence.change"].firstMatch, "change")
        look("change")
        try steps.tap(steps.button("action-cancel"), "close the change", aboveBars: false)
        try steps.tap(cancel, "cancel the report")
        look("cancel")
        try steps.tap(send, "confirm", aboveBars: false)
        try steps.wait("the report left the page", timeout: 40) { !cancel.exists }
        try steps.tap(steps.button("absence-notice-history"), "every report")
        try steps.wait("the cancelled report", timeout: 40) { self.steps.any("absence-notice-state-cancelled").exists }
        look("all reports")
    }

    func testTheOfficeOpensTheAnnouncedPupilsFromHome() throws {
        try start()
        let line = app.descendants(matching: .any)["home.announced"].firstMatch
        // Not `steps.enter`: the office Home's school row gives no value for it to wait on.
        let role = app.buttons["demo-bar.role"]
        try steps.wait("the demo entrance or the demo bar", timeout: 40) { self.steps.entrance.exists || role.exists }
        let viaSheet = role.exists
        if viaSheet { role.tap() }
        try steps.tap(viaSheet ? steps.roleRow(director) : steps.persona(director), "the director", aboveBars: false)
        try steps.wait("the director's Home", timeout: 150) { self.app.buttons["home.notifications"].exists }
        try steps.reveal(line, "how many are announced")
        look("office home")
        line.tap()
        try steps.wait("the announced view", timeout: 40) { self.steps.button("contact-view-announced", prefix: true).isSelected }
        look("announced view")
    }
}
