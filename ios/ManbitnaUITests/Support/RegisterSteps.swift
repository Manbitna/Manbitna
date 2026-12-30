import XCTest

/// Single-line messages of `locales/{ar,fr,en}.ftl`, read from the repository on this Mac, so a test finds a
/// label by its Fluent id instead of repeating the wording (and fails when the id disappears). The app speaks
/// the person's language once it knows the person (the fixture teachers read French, the demo teacher Arabic),
/// so a label is matched in any of the three.
struct RegisterLocale {
    private var messages: [UILanguage: [String: String]] = [:]

    init(file: StaticString = #filePath) {
        let root = URL(fileURLWithPath: "\(file)")
            .deletingLastPathComponent().deletingLastPathComponent()
            .deletingLastPathComponent().deletingLastPathComponent()
        for language in [UILanguage.ar, .fr, .en] {
            let url = root.appendingPathComponent("locales/\(language.rawValue).ftl")
            guard let text = try? String(contentsOf: url, encoding: .utf8) else { continue }
            var table: [String: String] = [:]
            for line in text.split(separator: "\n") {
                guard let range = line.range(of: " = "), !line.hasPrefix(" "), !line.hasPrefix("#") else { continue }
                table[String(line[..<range.lowerBound])] = String(line[range.upperBound...])
            }
            messages[language] = table
        }
    }

    /// The message in every language that has it.
    func all(_ id: String) -> [String] {
        let found = [UILanguage.ar, .fr, .en].compactMap { messages[$0]?[id] }
        if found.isEmpty { XCTFail("locales/*.ftl has no single-line message '\(id)'") }
        return found
    }

    /// The words before the first placeholder (`"Received at { $time }"` gives `"Received at"`), in every language.
    func leads(_ id: String) -> [String] {
        all(id).map { text in
            let cut = text.firstIndex(of: "{").map { String(text[..<$0]) } ?? text
            return cut.trimmingCharacters(in: .whitespaces)
        }
    }

    /// A predicate on `label`: exactly one of the message's texts, or starting with / containing one of them.
    func label(_ id: String, _ match: Match = .equals, leadOnly: Bool = false) -> NSPredicate {
        let texts = leadOnly ? leads(id) : all(id)
        return NSCompoundPredicate(orPredicateWithSubpredicates: texts.map {
            NSPredicate(format: "label \(match.rawValue) %@", $0)
        })
    }

    enum Match: String {
        case equals = "=="
        case startsWith = "BEGINSWITH"
        case contains = "CONTAINS"
    }
}

/// One pupil of a register as the screen shows it.
struct RegisterPupil: Equatable {
    var name: String
    var mark: String
}

/// Navigation and reading steps of the register journeys (017 T034, V1 to V3), Arabic labels from the Fluent
/// files. A struct over a launched app, so its names cannot clash with the helpers of other test classes;
/// build a new one after each relaunch.
@MainActor
struct RegisterSteps {
    let app: XCUIApplication
    let l10n = RegisterLocale()

    static let teacherName = "أمينة بوزيد"

    // MARK: Elements

    /// The button whose label is the message `id` (in whichever language the app speaks).
    func button(_ id: String, _ match: RegisterLocale.Match = .equals) -> XCUIElement {
        app.buttons.element(matching: l10n.label(id, match)).firstMatch
    }

    func staticText(_ id: String, _ match: RegisterLocale.Match = .equals, leadOnly: Bool = false) -> XCUIElement {
        app.staticTexts.element(matching: l10n.label(id, match, leadOnly: leadOnly)).firstMatch
    }

    var navRegisters: XCUIElement { button("nav-registers", .startsWith) }
    var registerRows: XCUIElementQuery { app.buttons.matching(identifier: "register-row") }
    /// The school's receipt of the final register ("received the final register at …").
    var finalReceipt: XCUIElement { staticText("register-final-received-at", .contains, leadOnly: true) }
    /// "Sending failed. The marks stay saved on this phone.", said right after a send the school did not answer.
    var sendFailedLabel: XCUIElement { staticText("sync-failed", .equals) }
    var submit: XCUIElement { app.buttons["register-submit"].firstMatch }
    var markRemaining: XCUIElement { app.buttons["register-mark-remaining"].firstMatch }
    var progress: XCUIElement { app.descendants(matching: .any)["register-progress"].firstMatch }

    /// Waits until one of `elements` exists; returns it, or nil after `timeout`.
    func firstToExist(_ elements: [XCUIElement], timeout: TimeInterval = 20) -> XCUIElement? {
        let found = XCTNSPredicateExpectation(
            predicate: NSPredicate { _, _ in elements.contains { $0.exists } }, object: nil
        )
        guard XCTWaiter().wait(for: [found], timeout: timeout) == .completed else { return nil }
        return elements.first { $0.exists }
    }

    // MARK: Entering

    /// The demo teacher's Home on a copy of the school no earlier test has touched: from the entrance, or
    /// from the demo bar of a copy this phone still holds, then "start over".
    func enterDemoTeacherOnFreshCopy(file: StaticString = #filePath, line: UInt = #line) {
        enterDemoTeacher(file: file, line: line)
        startOver(file: file, line: line)
    }

    /// Enters the demo as the teacher on the entrance; in the teacher role already (a copy this phone holds)
    /// it only waits for Home.
    func enterDemoTeacher(file: StaticString = #filePath, line: UInt = #line) {
        let persona = button(containing: Self.teacherName)
        let bar = button("demo-bar-role")
        // A Home card names the teacher too, so the demo bar decides which of the two screens this is.
        XCTAssertNotNil(firstToExist([bar, persona], timeout: 60), "the demo entrance or the demo bar", file: file, line: line)
        // A copy this phone remembers may have been erased with the devserver's database: the entrance says so
        // and forgets it, so the second try makes a new one.
        for _ in 0..<2 where !bar.exists {
            persona.tap()
            _ = bar.waitForExistence(timeout: 45)
        }
        XCTAssertTrue(bar.waitForExistence(timeout: 60), "the demo bar after entering", file: file, line: line)
        // A copy this phone holds may be in another role (an earlier test's): change to the teacher by the role sheet.
        if !navRegisters.waitForExistence(timeout: 10) {
            bar.tap()
            let row = button(containing: Self.teacherName)
            XCTAssertTrue(row.waitForExistence(timeout: 15), "the role sheet lists the teacher", file: file, line: line)
            row.tap()
        }
        XCTAssertTrue(navRegisters.waitForExistence(timeout: 60), "the teacher's Home", file: file, line: line)
    }

    func button(containing text: String) -> XCUIElement {
        app.buttons.element(matching: NSPredicate(format: "label CONTAINS %@", text)).firstMatch
    }

    /// Demo bar, "start over": the copy is erased and made again (010 FR-009), so every register is as new.
    func startOver(file: StaticString = #filePath, line: UInt = #line) {
        let menu = button("demo-bar-menu")
        XCTAssertTrue(menu.waitForExistence(timeout: 30), "the demo bar menu", file: file, line: line)
        menu.tap()
        let startOver = button("demo-bar-start-over")
        XCTAssertTrue(startOver.waitForExistence(timeout: 10), "'start over' in the demo menu", file: file, line: line)
        startOver.tap()
        let confirm = button("demo-start-over-confirm")
        XCTAssertTrue(confirm.waitForExistence(timeout: 10), "the start over confirmation", file: file, line: line)
        confirm.tap()
        XCTAssertTrue(confirm.waitForNonExistence(timeout: 60), "the copy was made again", file: file, line: line)
        XCTAssertTrue(navRegisters.waitForExistence(timeout: 60), "the teacher's Home after start over", file: file, line: line)
    }

    // MARK: Fixture people

    private var emailField: XCUIElement { app.textFields.firstMatch }
    private var contextSignOut: XCUIElement { button("action-sign-out") }

    /// Leaves whoever this phone still holds a session for (an earlier test), so the sign-in screen shows.
    func ensureSignedOut(file: StaticString = #filePath, line: UInt = #line) {
        let account = button("nav-account")
        let found = firstToExist([emailField, account, contextSignOut], timeout: 60)
        XCTAssertNotNil(found, "the sign-in screen, the school's Home or the context choice", file: file, line: line)
        if emailField.exists { return }
        if account.exists {
            signOutFromAccount(file: file, line: line)
        } else {
            contextSignOut.tap()
        }
        // Marks an earlier test left on the phone make the app ask first: they are of no use to this test.
        let discard = button("offline-signout-confirm")
        if firstToExist([emailField, discard], timeout: 60) === discard { discard.tap() }
        XCTAssertTrue(emailField.waitForExistence(timeout: 60), "the sign-in screen after signing out", file: file, line: line)
    }

    /// Types the email, then the code the devserver's dev mailer holds, then picks the teacher context
    /// when the person has more than one. Ends on the teacher's Home.
    func signIn(_ person: FixturePerson, file: StaticString = #filePath, line: UInt = #line) async throws {
        ensureSignedOut(file: file, line: line)
        let before = try await DevOutbox.count(to: person.email)
        emailField.tap()
        emailField.typeText(person.email)
        let send = button("sign-in-submit")
        if send.isHittable { send.tap() } else { emailField.typeText("\n") }
        let confirm = button("sign-in-code-submit")
        XCTAssertTrue(confirm.waitForExistence(timeout: 30), "the code step", file: file, line: line)
        // The school mails an address three codes per 15 minutes (001 `request_sign_in_code`): a run that signs
        // the same person in a fourth time needs a fresh devserver.
        guard let code = try? await DevOutbox.code(to: person.email, after: before) else {
            return XCTFail(
                "no sign-in code mailed to \(person.email): three codes per address per 15 minutes, restart the fixtures devserver between tests",
                file: file, line: line
            )
        }
        let codeField = app.textFields.firstMatch
        XCTAssertTrue(codeField.waitForExistence(timeout: 10), "the code field", file: file, line: line)
        codeField.tap()
        codeField.typeText(code)
        let teacherContext = app.buttons.element(matching: l10n.label("role-teacher", .contains)).firstMatch
        // The sixth digit confirms the code by itself; the button is for a code that did not.
        if firstToExist([navRegisters, teacherContext], timeout: 5) == nil, confirm.exists, confirm.isEnabled { confirm.tap() }
        XCTAssertNotNil(firstToExist([navRegisters, teacherContext], timeout: 60), "Home or the context choice", file: file, line: line)
        if teacherContext.exists && !navRegisters.exists { teacherContext.tap() }
        XCTAssertTrue(navRegisters.waitForExistence(timeout: 60), "the teacher's Home", file: file, line: line)
    }

    // MARK: Registers

    /// "No registers due in this range."
    var emptyList: XCUIElement { app.descendants(matching: .any).element(matching: l10n.label("register-empty")).firstMatch }

    /// Opens Registers from the bar and waits for the list; returns whether it has registers (a school with
    /// none today shows the empty message).
    @discardableResult
    func openRegisters(file: StaticString = #filePath, line: UInt = #line) -> Bool {
        XCTAssertTrue(navRegisters.waitForExistence(timeout: 60), "Registers in the bar", file: file, line: line)
        navRegisters.tap()
        let shown = firstToExist([registerRows.firstMatch, emptyList], timeout: 60)
        XCTAssertNotNil(shown, "the register list", file: file, line: line)
        return shown === nil ? false : registerRows.firstMatch.exists
    }

    /// The rows of the registers the school still waits for, in the list.
    var untouchedRows: XCUIElementQuery { registerRows.matching(l10n.label("register-status-untouched", .contains)) }

    /// Opens the first register that is not started and that the teacher may still mark (one the school made
    /// read-only, as the oldest of the demo school becomes once its window closes, has no "mark remaining" button),
    /// and returns it, nil when the list has none. The register stays open on screen.
    func openWritableRegister(file: StaticString = #filePath, line: UInt = #line) -> RegisterKey? {
        for index in 0..<4 {
            let row = untouchedRows.element(boundBy: index)
            guard revealRow(row) else { return nil }
            let parts = row.label.components(separatedBy: CharacterSet(charactersIn: "،,"))
                .map { $0.trimmingCharacters(in: CharacterSet.whitespaces.union(CharacterSet(charactersIn: "\u{200F}\u{200E}"))) }
            let key = RegisterKey(group: parts.first ?? "", day: parts.dropFirst().first ?? "")
            row.tap()
            XCTAssertTrue(progress.waitForExistence(timeout: 30), "the register opens", file: file, line: line)
            if markRemaining.waitForExistence(timeout: 10) { return key }
            back()
            XCTAssertTrue(registerRows.firstMatch.waitForExistence(timeout: 20), "back on the register list", file: file, line: line)
        }
        return nil
    }

    /// A register of the list by what does not change when it is marked: its group and its day (the rest of
    /// the row, the state chips, does).
    struct RegisterKey {
        var group: String
        var day: String
    }

    /// Scrolls the list until `row` is on screen: it is built lazily, so a row far down does not exist yet.
    @discardableResult
    func revealRow(_ row: XCUIElement) -> Bool {
        _ = row.waitForExistence(timeout: 20)
        var swipes = 0
        while !(row.exists && row.isHittable), swipes < 10 {
            app.swipeUp()
            swipes += 1
        }
        return row.exists && row.isHittable
    }

    func row(_ key: RegisterKey) -> XCUIElement {
        registerRows.matching(NSPredicate(format: "label CONTAINS %@ AND label CONTAINS %@", key.group, key.day)).firstMatch
    }

    /// Opens the register of `key` (scrolling the list to it) and waits for its progress card.
    func openRegister(_ key: RegisterKey, file: StaticString = #filePath, line: UInt = #line) {
        let row = row(key)
        XCTAssertTrue(revealRow(row), "the register \(key.group), \(key.day) in the list", file: file, line: line)
        row.tap()
        XCTAssertTrue(progress.waitForExistence(timeout: 30), "the register opens", file: file, line: line)
    }

    func back() {
        let bar = button("action-back")
        if bar.waitForExistence(timeout: 10) { bar.tap() }
    }

    /// "marked" and "total" of the progress card ("3 of 11 marked, 8 left").
    func counts(file: StaticString = #filePath, line: UInt = #line) -> (marked: Int, total: Int) {
        XCTAssertTrue(progress.waitForExistence(timeout: 20), "the progress card", file: file, line: line)
        let numbers = Self.numbers(in: progress.label)
        XCTAssertGreaterThanOrEqual(numbers.count, 2, "progress label '\(progress.label)'", file: file, line: line)
        return (numbers.first ?? -1, numbers.dropFirst().first ?? -1)
    }

    static func numbers(in text: String) -> [Int] {
        var result: [Int] = []
        var current = ""
        for character in text {
            if let digit = character.wholeNumberValue { current += String(digit) } else if !current.isEmpty {
                result.append(Int(current) ?? -1)
                current = ""
            }
        }
        if !current.isEmpty { result.append(Int(current) ?? -1) }
        return result
    }

    // MARK: Reading the screen in one query

    private func flatten(_ node: any XCUIElementSnapshot) -> [any XCUIElementSnapshot] {
        [node] + node.children.flatMap { flatten($0) }
    }

    func snapshot() throws -> [any XCUIElementSnapshot] {
        flatten(try app.snapshot())
    }

    /// Every pupil row of a register that can still be marked: the name and the word of its mark, taken from
    /// one snapshot (rows below the screen are in it too).
    func writablePupils() throws -> [RegisterPupil] {
        let nodes = try snapshot()
        return nodes.compactMap { node in
            guard node.elementType == .other, !node.label.isEmpty, let mark = node.value as? String,
                  node.children.contains(where: { $0.elementType == .staticText && $0.label == node.label })
            else { return nil }
            return RegisterPupil(name: node.label, mark: mark)
        }
    }

    /// Every pupil of the page, scrolling through it: a long roster is built lazily, so one snapshot holds
    /// only the rows near the screen. The snapshots overlap, and are joined on the names they share (two
    /// pupils may bear the same name). Ends at the top of the page.
    private func scrolled(total: Int, read: () throws -> [RegisterPupil]) throws -> [RegisterPupil] {
        var found = try read()
        var swipes = 0
        while found.count < total, swipes < 14 {
            app.swipeUp()
            swipes += 1
            let next = try read()
            var overlap = min(found.count, next.count)
            while overlap > 0, found.suffix(overlap).map(\.name) != next.prefix(overlap).map(\.name) { overlap -= 1 }
            found.removeLast(overlap)
            found += next
        }
        for _ in 0..<swipes { app.swipeDown() }
        return found
    }

    /// Every pupil of a register that can still be marked, with the word of the mark.
    func allWritablePupils(total: Int) throws -> [RegisterPupil] {
        try scrolled(total: total, read: writablePupils)
    }

    /// Every pupil of the school's final register, with the word of the mark.
    func allReadOnlyPupils(total: Int) throws -> [RegisterPupil] {
        try scrolled(total: total, read: readOnlyPupils)
    }

    /// The four mark buttons of the first pupil row, in their order (present, absent, late, excused); the rows
    /// may come a moment after the progress card.
    func markWords() throws -> [String] {
        for _ in 0..<20 {
            let words = try markWordsNow()
            if words.count == 4 { return words }
            _ = app.buttons["register-never-there"].waitForExistence(timeout: 0.5)
        }
        return try markWordsNow()
    }

    private func markWordsNow() throws -> [String] {
        let nodes = try snapshot()
        guard let row = nodes.first(where: { node in
            node.elementType == .other && !node.label.isEmpty && node.value is String
                && node.children.contains(where: { $0.elementType == .staticText && $0.label == node.label })
        }) else { return [] }
        var words: [String] = []
        for node in flatten(row) where node.elementType == .button && !node.label.isEmpty && !words.contains(node.label) {
            words.append(node.label)
        }
        return words
    }

    /// Every pupil of a register the school made read-only, as the screen shows it.
    func readOnlyPupils() throws -> [RegisterPupil] {
        try snapshot().filter { $0.identifier == "register-pupil" }.map { node in
            // One button per pupil, which opens the correction: "name, mark".
            let texts = node.label.components(separatedBy: ", ")
            return RegisterPupil(name: texts.first ?? "", mark: texts.dropFirst().first ?? "")
        }
    }

    /// Taps `word` in the row of `name`, scrolling to the row first (a banner that appears while marking pushes
    /// the rows down, and the buttons of a row off the screen are not built yet).
    func mark(_ name: String, as word: String, file: StaticString = #filePath, line: UInt = #line) {
        let row = app.otherElements.matching(NSPredicate(format: "label == %@", name)).firstMatch
        XCTAssertTrue(row.waitForExistence(timeout: 10), "the row of \(name)", file: file, line: line)
        // Between the school header and the send bar the whole row, buttons included, can be tapped; a row nearer
        // the edges is dragged to the middle of the page by the distance it is off, never a whole page at a time.
        for _ in 0..<8 {
            guard row.exists else { break }
            let middle = row.frame.midY
            if middle > 290 && middle < app.frame.height - 290 { break }
            let drag = max(-300, min(300, middle - app.frame.height * 0.45))
            let start = app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.62))
            start.press(forDuration: 0.05, thenDragTo: start.withOffset(CGVector(dx: 0, dy: -drag)))
        }
        let target = row.buttons.matching(NSPredicate(format: "label == %@", word)).firstMatch
        XCTAssertTrue(target.waitForExistence(timeout: 10), "'\(word)' of \(name)", file: file, line: line)
        target.tap()
    }

    // MARK: Account

    /// Account, "sign out", and "delete them and sign out" when the dialog about unsent marks appears.
    func signOutDeletingUnsent(file: StaticString = #filePath, line: UInt = #line) {
        let discard = button("offline-signout-confirm")
        signOutFromAccount(file: file, line: line)
        XCTAssertTrue(discard.waitForExistence(timeout: 20), "the dialog about unsent marks", file: file, line: line)
        discard.tap()
    }

    /// Account, "sign out": ends in the dialog about unsent marks when there are any, else signed out.
    func signOutFromAccount(file: StaticString = #filePath, line: UInt = #line) {
        let account = button("nav-account")
        XCTAssertTrue(account.waitForExistence(timeout: 30), "the account button", file: file, line: line)
        account.tap()
        let signOut = button("action-sign-out")
        XCTAssertTrue(reveal(signOut), "'sign out' on the account page", file: file, line: line)
        signOut.tap()
    }

    @discardableResult
    func reveal(_ element: XCUIElement, timeout: TimeInterval = 10) -> Bool {
        if element.waitForExistence(timeout: timeout), element.isHittable { return true }
        for _ in 0..<8 {
            app.swipeUp()
            if element.exists, element.isHittable { return true }
        }
        return false
    }
}
