import XCTest

/// Issue 165: pages that froze, ran off the screen or led nowhere, in the demo school (`Manbitna-Demo` scheme).
/// Run them on a small phone too (`DEST='platform=iOS Simulator,name=<an iPhone SE>'`).
@MainActor
final class PhonePagesTests: ManbitnaUITestCase {
    private let director = "نبيلة حداد"
    private let teacher = "أمينة بوزيد"
    private let finance = "حورية خليفي"
    private let guardian = "لينا عمراني"
    private var steps: OfficeSteps { OfficeSteps(app: app) }

    /// Enters as `name` and waits for the bar's Home tab.
    private func enter(_ name: String, largestText: Bool = false, cameraAsked: Bool = false) throws {
        guard TestServer.mode == .demo else { throw XCTSkip("the demo school needs MANBITNA_TEST_MODE=demo") }
        let next = try AppLaunch(largestText: largestText).makeApp()
        if cameraAsked { next.resetAuthorizationStatus(for: .camera) }
        try launch(next)
        let role = app.buttons["demo-bar.role"]
        let entrance = app.buttons["Français"].firstMatch
        XCTAssertNotNil(steps.firstToExist([role, entrance], timeout: 40), "the demo entrance or the demo bar")
        if role.exists { role.tap() }
        steps.tap(steps.button(containing: name), name)
        XCTAssertTrue(steps.button(startingWith: "الرئيسية").waitForExistence(timeout: 90), "\(name)'s shell")
    }

    /// 051 FR-018, 017 FR-041: «المدرسة» scrolls to its last row and stays alive.
    func testSchoolTabScrollsToTheAdministration() throws {
        for largest in [false, true] {
            try enter(director, largestText: largest)
            steps.button(startingWith: "المدرسة").tap()
            XCTAssertTrue(app.buttons["school.Search"].waitForExistence(timeout: 20))
            for _ in 0..<(largest ? 6 : 2) { app.swipeUp() }
            for _ in 0..<2 { app.swipeDown() }
            steps.tap(app.buttons["school.admin"], "the administration")
            XCTAssertTrue(app.buttons["admin.settings"].waitForExistence(timeout: 20), "the administration opens")
        }
    }

    /// 051: the teacher's Home scrolls to its end and back.
    func testTeacherHomeScrollsToItsEnd() throws {
        try enter(teacher)
        for _ in 0..<4 { app.swipeUp() }
        for _ in 0..<4 { app.swipeDown() }
        steps.button(startingWith: "جدولي").tap()
        XCTAssertTrue(steps.button(startingWith: "الأسبوع").waitForExistence(timeout: 20), "the week opens")
        // A register is built the same way (`MbTaskScaffold`).
        steps.tap(steps.button(startingWith: "السجلات"), "the registers")
        // In the evening nothing is left to do: a sent register is built the same.
        let register = steps.text(containing: "العربية للمبتدئين")
        // The first tap on the half-hidden view tab may only bring it into sight.
        for _ in 0..<2 where !register.waitForExistence(timeout: 10) { steps.tap(steps.button(startingWith: "المرسلة"), "the sent view") }
        steps.tap(register, "a register")
        for _ in 0..<3 { app.swipeUp() }
        for _ in 0..<3 { app.swipeDown() }
        steps.attachScreen("register")
    }

    /// 012 FR-021 to FR-025: each home opens on what is due today and scrolls to its end.
    func testEachHomeOpensOnWhatIsDue() throws {
        for (name, first) in [
            (teacher, "teacher.next-session"), (director, "home.registers"), (finance, "home.record-payment"), (guardian, "family.message"),
        ] {
            try enter(name)
            XCTAssertTrue(app.descendants(matching: .any)[first].firstMatch.waitForExistence(timeout: 30), "\(name): \(first)")
            sleep(3)
            for part in 1...5 {
                steps.attachScreen("home \(first) \(part)")
                app.swipeUp()
            }
            for _ in 0..<5 { app.swipeDown() }
            XCTAssertTrue(app.descendants(matching: .any)[first].firstMatch.waitForExistence(timeout: 20), "\(name): still there")
        }
    }

    /// 028 FR-005: a lesson opened from «القادمة», where only its session is known, still says which class and when.
    func testAnUpcomingLessonNamesItsClassAndDay() throws {
        try enter(teacher)
        steps.button(startingWith: "جدولي").tap()
        steps.tap(steps.button(startingWith: "السجلات"), "the registers")
        steps.tap(steps.button(startingWith: "القادمة"), "the upcoming view")
        let row = app.buttons.matching(NSPredicate(format: "label CONTAINS '–'")).firstMatch
        XCTAssertTrue(row.waitForExistence(timeout: 20), "an upcoming lesson")
        row.tap()
        XCTAssertTrue(steps.text("قادمة").waitForExistence(timeout: 20), "the lesson's header")
        steps.attachScreen("upcoming lesson")
    }

    /// The pages built like the two that froze (issue 165 item 1): the administration and the family home.
    func testAdministrationAndFamilyHomeScrollToTheirEnds() throws {
        try enter(director)
        steps.button(startingWith: "المدرسة").tap()
        steps.tap(app.buttons["school.admin"], "the administration")
        for _ in 0..<3 { app.swipeUp() }
        for _ in 0..<3 { app.swipeDown() }
        XCTAssertTrue(app.buttons["admin.people"].waitForExistence(timeout: 20))
        try enter(guardian)
        for _ in 0..<4 { app.swipeUp() }
        for _ in 0..<4 { app.swipeDown() }
        steps.button(startingWith: "الرسائل").tap()
        XCTAssertTrue(steps.button(startingWith: "المحادثات").waitForExistence(timeout: 20), "the messages open")
    }

    /// 006, 028: the amount is drawn while it is typed, and the bar leaves the room to the form (issue 165 items 5, 9).
    /// The digits went missing on a phone set to Arabic with an Arabic keyboard: run it on such a simulator too.
    func testAPaymentAmountIsDrawnWhileTyped() throws {
        try enter(finance)
        steps.button(startingWith: "المالية").tap()
        let payer = app.buttons.matching(NSPredicate(format: "label CONTAINS %@", "د.ج")).firstMatch
        steps.tap(payer, "a payer")
        steps.tap(steps.button("تسجيل دفعة"), "record a payment")
        let field = app.textFields["payment-amount"].firstMatch
        XCTAssertTrue(field.waitForExistence(timeout: 20), "the amount")
        let empty = ink(in: field)
        field.tap()
        field.typeText("1250")
        steps.attachScreen("amount while typing")
        XCTAssertEqual(field.value as? String, "1250")
        XCTAssertGreaterThan(ink(in: field), empty + 40, "the digits are drawn")
        XCTAssertTrue(app.keyboards.firstMatch.exists, "the on-screen keyboard")
        XCTAssertFalse(steps.button(startingWith: "الرئيسية").exists, "no bar over the keyboard")
        app.navigationBars.buttons["BackButton"].tap()
        XCTAssertTrue(steps.button(startingWith: "الرئيسية").waitForExistence(timeout: 10), "the bar is back")
    }

    /// 017 FR-041: at the largest text the bar stays inside the screen, so nothing of the page is cut.
    func testTheTeachersBarFitsTheScreenAtTheLargestText() throws {
        try enter(teacher, largestText: true)
        let window = app.windows.firstMatch.frame
        for name in ["الرئيسية", "جدولي", "المسح", "مجموعاتي", "الرسائل"] {
            let item = steps.button(startingWith: name)
            XCTAssertTrue(item.waitForExistence(timeout: 20), name)
            XCTAssertTrue(window.insetBy(dx: -0.5, dy: 0).contains(item.frame), "\(name) \(item.frame)")
        }
        steps.attachScreen("teacher home, largest text")
        for _ in 0..<8 { app.swipeUp() }
        for _ in 0..<8 { app.swipeDown() }
        steps.reveal(app.buttons.matching(NSPredicate(format: "label BEGINSWITH %@", "الأحد")).firstMatch)
        steps.attachScreen("teacher home days, largest text")
        steps.button(startingWith: "جدولي").tap()
        steps.reveal(app.buttons.matching(NSPredicate(format: "label BEGINSWITH %@", "الأحد")).firstMatch)
        steps.attachScreen("teacher week, largest text")
        try enter(guardian, largestText: true)
        steps.reveal(steps.button("كل الحضور"))
        steps.attachScreen("family week, largest text")
    }

    /// 019 FR-010, 033: the teacher's bar tabs show no back button, and «جدولي» shows the week under that name.
    func testTheTeachersTabsHaveNoBackAndTheWeekLoads() throws {
        try enter(teacher)
        steps.button(startingWith: "جدولي").tap()
        XCTAssertTrue(app.navigationBars["جدولي"].waitForExistence(timeout: 5), "the title from the start")
        XCTAssertTrue(app.descendants(matching: .any)["subject.week.extra.add"].waitForExistence(timeout: 20))
        XCTAssertFalse(steps.text(containing: "لا يتيح لك دورك").exists)
        XCTAssertFalse(steps.text("تعذّر تحميل الجدول").exists)
        XCTAssertTrue(app.navigationBars["جدولي"].exists)
        steps.attachScreen("teacher week")
        for tab in ["جدولي", "مجموعاتي", "المسح"] {
            steps.button(startingWith: tab).tap()
            allowCameraIfAsked(false)
            XCTAssertFalse(app.navigationBars.buttons["BackButton"].exists, "\(tab) has no back")
        }
        // A day of the Home opens the same week, with its way back.
        steps.button(startingWith: "الرئيسية").tap()
        steps.tap(app.buttons.matching(NSPredicate(format: "label MATCHES %@", "الأحد [0-9]+")).firstMatch, "a day of the week")
        XCTAssertTrue(app.descendants(matching: .any)["subject.week.extra.add"].waitForExistence(timeout: 20))
        XCTAssertFalse(steps.text(containing: "لا يتيح لك دورك").exists)
        XCTAssertTrue(app.navigationBars.buttons["BackButton"].exists)
    }

    /// 051 US3 scenario 4: back from a row of «المدرسة», after another of its tabs too, returns to «المدرسة».
    func testBackFromARowOfTheSchoolTabReturnsToIt() throws {
        try enter(director)
        steps.button(startingWith: "المدرسة").tap()
        steps.tap(app.buttons["school.students"], "the pupils")
        steps.tap(steps.button("أولياء الأمور"), "the guardians' tab")
        app.navigationBars.buttons["BackButton"].tap()
        XCTAssertTrue(app.buttons["school.students"].waitForExistence(timeout: 10), "«المدرسة» again")
    }

    /// 030 FR-005: the suggestion box lists its entries.
    func testTheSuggestionBoxLoads() throws {
        try enter(director)
        steps.button(startingWith: "الرسائل").tap()
        steps.tap(steps.button(startingWith: "صندوق الاقتراحات"), "the suggestion box")
        XCTAssertFalse(steps.text("تعذّر تحميل القائمة.").waitForExistence(timeout: 5))
        steps.attachScreen("suggestions")
    }

    /// 051 FR-006: the family home shows the way to the account and to signing out.
    func testTheFamilyHomeHasAnAccountButton() throws {
        try enter(guardian)
        let account = app.buttons["school-header.account"].firstMatch
        XCTAssertTrue(account.waitForExistence(timeout: 20))
        XCTAssertEqual(account.label, "حسابي")
        steps.attachScreen("family home")
        account.tap()
        XCTAssertTrue(app.navigationBars["حسابي"].waitForExistence(timeout: 10), "the account page")
        XCTAssertTrue(steps.reveal(steps.button("تسجيل الخروج")), "signing out")
    }

    /// 028 FR-010: a refused camera offers the phone's settings and the day's registers, and no viewfinder.
    func testARefusedCameraOffersTheSettingsAndTheRegisters() throws {
        try enter(teacher, cameraAsked: true)
        steps.button(startingWith: "المسح").tap()
        allowCameraIfAsked(false)
        XCTAssertTrue(steps.button("فتح الإعدادات").waitForExistence(timeout: 20))
        XCTAssertFalse(app.descendants(matching: .any)["scan.camera"].exists)
        XCTAssertFalse(steps.button("إعادة المحاولة").exists)
        steps.attachScreen("camera refused")
        steps.tap(steps.button("فتح سجلات اليوم"), "the day's registers")
        XCTAssertTrue(app.navigationBars["السجلات"].waitForExistence(timeout: 20))
    }

    /// 001 FR-028 (fixtures devserver, `Manbitna` scheme): an Arabic address stays under the field; the code page names
    /// the address, says the neutral sentence once and has the keyboard.
    func testSignInRefusesAnArabicAddressAndFocusesTheCode() throws {
        #if DEMO
        throw XCTSkip("the demo build has no sign-in screen: use the Manbitna scheme")
        #else
        guard TestServer.mode == .fixtures else { throw XCTSkip("needs the fixtures devserver") }
        try launch(AppLaunch())
        var email: XCUIElement { app.textFields["البريد الإلكتروني"] }
        XCTAssertTrue(email.waitForExistence(timeout: 40), "the sign-in screen")
        email.tap()
        steps.attachScreen("email keyboard")
        XCTAssertTrue(app.keyboards.keys["q"].exists || app.keyboards.keys["Q"].exists, "a Latin keyboard")
        email.typeText("أمينة@مدرسة.تونس")
        steps.tap(steps.button("إرسال الرمز"), "send the code")
        XCTAssertTrue(steps.text("أدخل بريدًا إلكترونيًا صحيحًا.").waitForExistence(timeout: 5))
        steps.attachScreen("address refused")
        try launch(AppLaunch())
        XCTAssertTrue(email.waitForExistence(timeout: 40))
        email.tap()
        email.typeText("amina@example.test")
        steps.tap(steps.button("إرسال الرمز"), "send the code")
        XCTAssertTrue(steps.text(containing: "amina@example.test").waitForExistence(timeout: 20), "the address")
        XCTAssertTrue(app.keyboards.firstMatch.waitForExistence(timeout: 10), "the code has the keyboard")
        XCTAssertFalse(steps.text(containing: "استخدم أحدث رمز").exists, "the neutral sentence once")
        steps.attachScreen("code page")
        #endif
    }

    private func allowCameraIfAsked(_ allow: Bool) {
        let alert = XCUIApplication(bundleIdentifier: "com.apple.springboard").alerts.firstMatch
        guard alert.waitForExistence(timeout: 3) else { return }
        alert.buttons.element(boundBy: allow ? 1 : 0).tap()
    }

    /// The dark pixels of an element: the text it draws, not the cursor or the border.
    private func ink(in element: XCUIElement) -> Int {
        guard let image = element.screenshot().image.cgImage else { return 0 }
        var pixels = [UInt8](repeating: 0, count: image.width * image.height * 4)
        pixels.withUnsafeMutableBytes { buffer in
            CGContext(
                data: buffer.baseAddress, width: image.width, height: image.height, bitsPerComponent: 8, bytesPerRow: image.width * 4,
                space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
            )?.draw(image, in: CGRect(x: 0, y: 0, width: image.width, height: image.height))
        }
        return stride(from: 0, to: pixels.count, by: 4).count { pixels[$0] < 90 && pixels[$0 + 1] < 90 && pixels[$0 + 2] < 90 }
    }
}
