import XCTest

/// 029 US9 (FR-032 to FR-036, SC-011): a teacher records a class from the group, loses the connection while saving,
/// keeps what was typed and sends it once. Runs against the demo devserver with the `Manbitna-Demo` scheme, in Arabic.
@MainActor
final class RecitationTests: ManbitnaUITestCase {
    private let teacher = "أمينة بوزيد"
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

    private func field(_ id: String) -> XCUIElement {
        app.textFields.matching(NSPredicate(format: "label == %@", labels.t(id))).firstMatch
    }

    private var recorded: Int {
        app.staticTexts.matching(NSPredicate(format: "label == %@", labels.t("recitation-recorded"))).count
    }

    func testATeacherRecordsAClassAcrossALostConnection() throws {
        guard TestServer.mode == .demo else { throw XCTSkip("needs the demo devserver: MANBITNA_TEST_MODE=demo") }
        proxy = try ConnectionProxy()
        try proxy.start()
        try launch(AppLaunch(connection: .url(proxy.apiURL), language: .ar))
        try steps.enter(teacher)

        try steps.tap(steps.tab("groups-teacher-title"), "my groups", aboveBars: false)
        let group = app.buttons.matching(NSPredicate(format: "label CONTAINS %@", "الأولى أ")).firstMatch
        try steps.wait("a group", timeout: 40) { group.exists }
        try steps.tap(group, "the group")
        try steps.tap(app.buttons["group.recite"], "the class sheet")
        let mark = app.textFields.matching(identifier: "record.mark").firstMatch
        try steps.wait("the first pupil's fields", timeout: 40) { mark.exists }
        look("class sheet")

        // Nothing is proposed to a pupil who has no new passage yet.
        let page = field("progress-page")
        if page.exists {
            try steps.tap(page, "the page")
            page.typeText("3")
        }
        let before = recorded
        try steps.tap(mark, "the mark")
        mark.typeText("17")
        proxy.cut()
        try steps.tap(app.buttons["record.save"], "save")
        let resend = steps.button("recitation-resend")
        try steps.wait("the sheet says it is not saved", timeout: 40) { resend.exists }
        XCTAssertEqual(mark.value as? String, "17", "what was typed stays")
        look("not saved")

        try proxy.restore()
        try steps.tap(resend, "send again")
        try steps.wait("one more recorded lesson", timeout: 40) { self.recorded == before + 1 }
        XCTAssertFalse(resend.exists)
        look("next pupil")
    }
}
