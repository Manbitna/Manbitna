import XCTest

/// Who acts in a journey and how they get in: a demo persona (the demo entrance or the demo bar, by the
/// persona's Arabic name) or a fixture person (the sign-in screen, the code read from the dev mailer).
enum UIActor: Equatable {
    case demo(String)
    /// `school` is the part of the school name that picks the role when one account holds several
    /// (the context chooser); nil when the person has one role.
    case fixture(FixturePerson, school: String? = nil)

    var name: String {
        switch self {
        case .demo(let name): name
        case .fixture(let person, _): person.email
        }
    }
}

/// The messages of `locales/{ar,fr,en}.ftl`, read from the repository on this Mac so the tests find controls
/// by their Fluent id and never type a user-facing string of their own. The language on screen is the
/// person's or the school's once known, not the launch language (research R10): a demo persona reads Arabic
/// whatever the launch says, so controls are matched by their wording in any of the three languages.
struct UILabels {
    let language: UILanguage
    private var tables: [UILanguage: [String: String]] = [:]

    init(_ language: UILanguage, file: StaticString = #filePath) {
        self.language = language
        let root = URL(fileURLWithPath: "\(file)")
            .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        for each in [UILanguage.ar, .fr, .en] {
            let url = root.appendingPathComponent("locales/\(each.rawValue).ftl")
            guard let text = try? String(contentsOf: url, encoding: .utf8) else { continue }
            var messages: [String: String] = [:]
            for line in text.split(separator: "\n") {
                guard let range = line.range(of: " = "), !line.hasPrefix(" "), !line.hasPrefix("#") else { continue }
                messages[String(line[..<range.lowerBound])] = String(line[range.upperBound...])
            }
            tables[each] = messages
        }
    }

    /// The wording in the launch language.
    func t(_ id: String) -> String { tables[language]?[id] ?? id }

    /// The wording of `id` in each language.
    func wordings(_ id: String) -> [String] {
        var seen: [String] = []
        for each in [UILanguage.ar, .fr, .en] {
            if let text = tables[each]?[id], !seen.contains(text) { seen.append(text) }
        }
        return seen.isEmpty ? [id] : seen
    }

    /// `label <operator> wording` for any wording of `id` (`==`, `BEGINSWITH`, `CONTAINS`, `ENDSWITH`).
    func predicate(_ id: String, _ op: String = "==") -> NSPredicate {
        NSCompoundPredicate(orPredicateWithSubpredicates: wordings(id).map { NSPredicate(format: "label \(op) %@", $0) })
    }

    func matches(_ id: String, _ label: String) -> Bool {
        wordings(id).contains { label.contains($0) }
    }
}

/// Steps shared by the journeys that cross the inbox: switching person, composing and opening a notice.
@MainActor
class InboxUITestCase: ManbitnaUITestCase {
    var language: UILanguage { .en }
    lazy var labels = UILabels(language)
    private var current: UIActor?
    /// Set by the first failed step: an async test goes on after a failure, so every later step does nothing
    /// instead of waiting out its timeout against a screen the journey has already lost.
    private(set) var halted = false

    /// Records the failure with the screen as the person saw it (its buttons and a screenshot), and halts.
    func fail(_ message: String, file: StaticString = #filePath, line: UInt = #line) {
        guard !halted else { return }
        halted = true
        let screen = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
        screen.lifetime = .keepAlways
        add(screen)
        let names = app.buttons.allElementsBoundByIndex.prefix(40).map(\.label).joined(separator: " | ")
        let texts = app.staticTexts.allElementsBoundByIndex.prefix(40).map(\.label).joined(separator: " | ")
        let others = app.otherElements.allElementsBoundByIndex.map(\.label).filter { !$0.isEmpty }.prefix(20).joined(separator: " | ")
        XCTFail("\(message). Buttons on screen: \(names). Texts: \(texts). Others: \(others)", file: file, line: line)
    }

    /// Waits for `element` and fails the journey when it does not show.
    func expect(_ element: XCUIElement, _ what: String, timeout: TimeInterval = 20, file: StaticString = #filePath, line: UInt = #line) {
        guard !halted else { return }
        if !element.waitForExistence(timeout: timeout) { fail("missing \(what)", file: file, line: line) }
    }

    /// Fails the journey when `condition` is false (and it has not already failed).
    func check(_ condition: @autoclosure () -> Bool, _ message: String, file: StaticString = #filePath, line: UInt = #line) {
        guard !halted else { return }
        if !condition() { fail(message, file: file, line: line) }
    }

    // MARK: Elements

    func button(_ id: String, prefix: Bool = false) -> XCUIElement {
        app.buttons.matching(labels.predicate(id, prefix ? "BEGINSWITH" : "==")).firstMatch
    }

    /// Whether the radio or checkbox named `id` is selected. Each shows twice in the accessibility tree at one
    /// frame (one carrying the selected trait), so `firstMatch` cannot be asked.
    func isChosen(_ id: String) -> Bool {
        app.buttons.matching(labels.predicate(id)).matching(NSPredicate(format: "selected == true")).firstMatch.exists
    }

    func any(labelContaining text: String) -> XCUIElement {
        app.descendants(matching: .any).matching(NSPredicate(format: "label CONTAINS %@", text)).firstMatch
    }

    func any(_ id: String) -> XCUIElement {
        app.descendants(matching: .any).matching(labels.predicate(id)).firstMatch
    }

    /// Scrolls with drags, in either direction, until the element is on screen above the keyboard. Frames, not
    /// `isHittable`: asking a covered or off-screen element whether it is hittable is itself an issue.
    func scrollTo(_ element: XCUIElement) {
        guard !halted else { return }
        let window = app.windows.firstMatch
        let screen = window.frame
        var tries = 0
        while tries < 14 {
            guard element.exists else { return }
            let frame = element.frame
            let keyboard = app.keyboards.firstMatch
            let bottom = keyboard.exists ? keyboard.frame.minY : screen.maxY - 20
            let top = screen.minY + 150
            let direction: CGFloat
            if frame.isEmpty || frame.maxY > bottom {
                direction = -1
            } else if frame.minY < top {
                direction = 1
            } else {
                return
            }
            let start = window.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: direction < 0 ? 0.6 : 0.3))
            start.press(forDuration: 0.05, thenDragTo: start.withOffset(CGVector(dx: 0, dy: direction * 200)))
            tries += 1
        }
    }

    func tap(
        _ element: XCUIElement, _ what: String, timeout: TimeInterval = 20, scroll: Bool = true,
        file: StaticString = #filePath, line: UInt = #line
    ) {
        expect(element, what, timeout: timeout, file: file, line: line)
        guard !halted else { return }
        if scroll { scrollTo(element) }
        // A tap lands by coordinates: let a layout that is still moving (a list that collapses, a page that
        // scrolls on) come to rest first.
        var last = CGRect.null
        waitUntil("\(what) to come to rest", timeout: 10, file: file, line: line) {
            guard element.exists else { return true }
            let frame = element.frame
            defer { last = frame }
            return frame == last
        }
        element.tap()
    }

    func waitUntil(
        _ what: String, timeout: TimeInterval = 20, file: StaticString = #filePath, line: UInt = #line,
        _ condition: @escaping () -> Bool
    ) {
        guard !halted else { return }
        let done = XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in condition() }, object: nil)
        if XCTWaiter().wait(for: [done], timeout: timeout) != .completed { fail("timed out: \(what)", file: file, line: line) }
    }

    /// A text field or view whose label is the Fluent message `id` (a vertical field reads as either).
    func field(_ id: String) -> XCUIElement {
        app.descendants(matching: .any).matching(
            NSCompoundPredicate(andPredicateWithSubpredicates: [
                NSPredicate(
                    format: "elementType == %d OR elementType == %d",
                    XCUIElement.ElementType.textField.rawValue, XCUIElement.ElementType.textView.rawValue
                ),
                labels.predicate(id),
            ])
        ).firstMatch
    }

    func goBack() {
        guard !halted else { return }
        let own = button("action-back")
        let bar = app.navigationBars.firstMatch.buttons.firstMatch
        if own.exists, own.isHittable { own.tap() } else if bar.exists { bar.tap() } else { fail("no way back") }
    }

    // MARK: Signing in and switching person

    /// Starts the app and puts `actor` on its Home, whoever the phone held before.
    func begin(as actor: UIActor, _ launch: AppLaunch? = nil) async throws {
        current = nil
        halted = false
        try self.launch(launch ?? AppLaunch(language: language))
        try await switchTo(actor)
    }

    /// Signs the current person out and `actor` in; does nothing when `actor` is already in.
    func switchTo(_ actor: UIActor) async throws {
        if current == actor || halted { return }
        switch actor {
        case .demo(let name): enterDemo(name)
        case .fixture(let person, let school): try await signIn(person, school: school)
        }
        current = actor
    }

    private func enterDemo(_ name: String) {
        let persona = app.buttons.matching(NSPredicate(format: "label CONTAINS %@", name)).firstMatch
        let role = button("demo-bar-role")
        waitUntil("the demo entrance or the demo bar", timeout: 40) { persona.exists || role.exists }
        if persona.exists {
            scrollTo(persona)
            persona.tap()
        } else {
            role.tap()
            let row = app.buttons.matching(NSPredicate(format: "label CONTAINS %@", name)).firstMatch
            tap(row, "\(name) in the role sheet")
        }
        expect(role, "the demo bar after entering as \(name)", timeout: 40)
    }

    private func textField(_ id: String) -> XCUIElement {
        app.textFields.matching(labels.predicate(id)).firstMatch
    }

    private func signIn(_ person: FixturePerson, school: String?) async throws {
        let account = button("nav-account")
        let email = textField("sign-in-email-label")
        waitUntil("the sign-in screen or a signed-in app", timeout: 40) { email.exists || account.exists }
        if !email.exists {
            account.tap()
            tap(button("action-sign-out"), "sign out")
        }
        expect(email, "the sign-in screen", timeout: 30)
        guard !halted else { return }
        let before = try await DevOutbox.count(to: person.email)
        email.tap()
        email.typeText(person.email)
        tap(button("sign-in-submit"), "send code")
        var mailed = try? await DevOutbox.code(to: person.email, after: before)
        if mailed == nil {
            // The school mails an address one code a minute: the app offers "resend" when the minute is over.
            let resend = button("sign-in-code-resend")
            waitUntil("the code can be asked for again", timeout: 90) { resend.exists && resend.isEnabled }
            guard !halted else { return }
            resend.tap()
            mailed = try await DevOutbox.code(to: person.email, after: before)
        }
        guard let code = mailed else { return fail("no code for \(person.email)") }
        let codeField = textField("sign-in-code-label")
        expect(codeField, "the code field")
        guard !halted else { return }
        codeField.tap()
        codeField.typeText(code)
        let chooser = app.staticTexts.matching(labels.predicate("choose-title")).firstMatch
        let messages = button("nav-messages", prefix: true)
        waitUntil("signed in", timeout: 40) { chooser.exists || messages.exists || account.exists }
        if chooser.exists {
            guard let school else { return fail("\(person.email) holds several roles: name the school") }
            tap(app.buttons.matching(NSPredicate(format: "label CONTAINS %@", school)).firstMatch, "the \(school) role")
        }
    }

    // MARK: Inbox

    func openInbox(office: Bool) {
        if office {
            // The office home shows blocks, not links (017 FR-036): the inbox is the first entry of the drawer.
            tap(button("nav-label"), "the menu button")
            tap(button("inbox-title"), "the inbox entry of the drawer")
        } else {
            tap(button("nav-messages", prefix: true), "the Messages tab")
        }
    }

    /// The office writes a notice for `audience` (a Fluent id of the audience choices), asking for an
    /// acknowledgement, previews the audience and publishes it. Ends on the published notice.
    ///
    /// The audience is chosen first, then the text is typed and saved as a draft. The draft is then reopened from the
    /// drafts list for the rest: the keyboard stays up while the text field has focus and covers the buttons below
    /// the form, and a test cannot drag it away the way a thumb does. The form is read-only while a save is under
    /// way, so each change waits for the save it triggers.
    func publishNotice(body: String, audience: String) {
        openInbox(office: true)
        tap(button("inbox-drafts"), "drafts")
        tap(button("inbox-new-draft"), "new draft")
        tap(button(audience), "the audience choice")
        waitUntil("the audience is chosen") { self.isChosen(audience) }
        expect(any("inbox-saved"), "the audience is saved", timeout: 30)
        let text = field("inbox-body")
        tap(text, "the notice text")
        if !halted { text.typeText(body) }
        expect(any("inbox-saved"), "the text is saved", timeout: 30)
        goBack()
        let draft = app.buttons.matching(NSPredicate(format: "label CONTAINS %@", body)).firstMatch
        tap(draft, "the saved draft in the drafts list", timeout: 30)
        tap(button("inbox-request-ack"), "request acknowledgement")
        waitUntil("the acknowledgement is requested") { self.isChosen("inbox-request-ack") }
        let preview = button("inbox-preview")
        waitUntil("the preview is allowed", timeout: 30) { preview.isEnabled }
        tap(preview, "preview")
        tap(button("inbox-publish"), "publish", timeout: 40)
        expect(any(labelContaining: body), "the published notice shows its text", timeout: 40)
    }

    /// Opens the notice named by `marker` from the person's inbox list.
    func openNotice(_ marker: String, office: Bool) {
        openInbox(office: office)
        // The office finds what it published under Sent; a recipient finds it in the inbox.
        if office { tap(button("inbox-sent"), "the Sent list") }
        let row = app.descendants(matching: .any).matching(identifier: "inbox.notice")
            .matching(NSPredicate(format: "label CONTAINS %@", marker)).firstMatch
        tap(row, "the notice in the inbox list", timeout: 40)
        expect(any(labelContaining: marker), "the notice screen")
    }

    /// The rows of the recipient status of the open notice whose state reads `stateId`: one combined
    /// "recipient, state" text per row (the row's own parts are left out).
    func recipientRows(_ stateId: String) -> XCUIElementQuery {
        app.staticTexts.matching(NSCompoundPredicate(andPredicateWithSubpredicates: [
            labels.predicate(stateId, "ENDSWITH"),
            NSCompoundPredicate(notPredicateWithSubpredicate: labels.predicate(stateId)),
        ]))
    }

    /// The status row of `name` when it reads `stateId`.
    func recipientRow(_ name: String, _ stateId: String) -> XCUIElement {
        recipientRows(stateId).matching(NSPredicate(format: "label CONTAINS %@", name)).firstMatch
    }

    /// Opens the recipient status of the open notice and loads every page of it.
    func openRecipientStatus() {
        tap(button("inbox-recipient-status"), "recipient status")
        expect(any("inbox-recipient-status"), "the recipient status page")
        for _ in 0..<20 {
            guard !halted, button("inbox-more").waitForExistence(timeout: 3) else { return }
            tap(button("inbox-more"), "show more recipients")
        }
    }

    /// The demo bar's "start over": the visitor's copy of the school is made again, so every register is not started.
    func startOverDemo() {
        tap(button("demo-bar-menu"), "the demo menu")
        // A menu item is not on the page: dragging the window to reach it would close the menu.
        tap(button("demo-bar-start-over"), "start over", scroll: false)
        let confirm = app.buttons.matching(labels.predicate("demo-start-over-confirm"))
        expect(confirm.firstMatch, "the start over confirmation")
        guard !halted else { return }
        confirm.element(boundBy: max(0, confirm.count - 1)).tap()
        waitUntil("the copy is made again", timeout: 90) { !confirm.firstMatch.exists }
        expect(button("demo-bar-role"), "the demo bar on the fresh copy", timeout: 60)
    }

    /// Signs the current person out from the account page.
    func signOut() {
        tap(button("nav-account"), "the account page")
        tap(button("action-sign-out"), "sign out")
        current = nil
    }
}
