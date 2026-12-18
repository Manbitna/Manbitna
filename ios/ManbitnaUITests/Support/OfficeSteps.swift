import UIKit
import XCTest

/// Navigation steps of the office journeys (017 T059), with Arabic labels: once the demo school is known its
/// own language replaces the launch language. A struct rather than methods on `ManbitnaUITestCase`, so its
/// names cannot clash with the private helpers of other test classes.
@MainActor
struct OfficeSteps {
    let app: XCUIApplication

    func button(_ label: String) -> XCUIElement {
        app.buttons.element(matching: NSPredicate(format: "label == %@", label)).firstMatch
    }

    func button(startingWith label: String) -> XCUIElement {
        app.buttons.element(matching: NSPredicate(format: "label BEGINSWITH %@", label)).firstMatch
    }

    func button(containing label: String) -> XCUIElement {
        app.buttons.element(matching: NSPredicate(format: "label CONTAINS %@", label)).firstMatch
    }

    /// Any element whose label is exactly `label`.
    func text(_ label: String) -> XCUIElement {
        app.descendants(matching: .any).element(matching: NSPredicate(format: "label == %@", label)).firstMatch
    }

    func text(containing label: String) -> XCUIElement {
        app.descendants(matching: .any).element(matching: NSPredicate(format: "label CONTAINS %@", label)).firstMatch
    }

    /// Waits until one of `elements` exists; returns it, or nil after `timeout`.
    func firstToExist(_ elements: [XCUIElement], timeout: TimeInterval = 20) -> XCUIElement? {
        let found = XCTNSPredicateExpectation(
            predicate: NSPredicate { _, _ in elements.contains { $0.exists } }, object: nil
        )
        guard XCTWaiter().wait(for: [found], timeout: timeout) == .completed else { return nil }
        return elements.first { $0.exists }
    }

    /// Enters the demo as the persona named `name`, from the entrance or through the demo bar's role change.
    func enterDemo(as name: String, file: StaticString = #filePath, line: UInt = #line) {
        let persona = button(containing: name)
        let change = button("تغيير الدور")
        XCTAssertNotNil(firstToExist([persona, change], timeout: 40), "the demo entrance or the demo bar", file: file, line: line)
        if !persona.exists {
            change.tap()
            XCTAssertTrue(persona.waitForExistence(timeout: 15), "the role sheet lists \(name)", file: file, line: line)
        }
        persona.tap()
        XCTAssertTrue(
            button("المزيد").waitForExistence(timeout: 40), "the office shell opens", file: file, line: line
        )
    }

    /// Scrolls the current page until `element` is hittable.
    @discardableResult
    func reveal(_ element: XCUIElement, timeout: TimeInterval = 10) -> Bool {
        if element.waitForExistence(timeout: timeout), element.isHittable { return true }
        for _ in 0..<8 {
            app.swipeUp()
            if element.exists, element.isHittable { return true }
        }
        for _ in 0..<16 {
            app.swipeDown()
            if element.exists, element.isHittable { return true }
        }
        return false
    }

    func tap(_ element: XCUIElement, _ what: String, file: StaticString = #filePath, line: UInt = #line) {
        if !reveal(element) { attachScreen("not found: \(what)") }
        XCTAssertTrue(element.exists, "not found: \(what)", file: file, line: line)
        element.tap()
    }

    /// Taps the button named `label` that can be tapped right now, scrolling until one can. Used where
    /// a sheet covers a page that has a button of the same name.
    func tapUsable(_ label: String, file: StaticString = #filePath, line: UInt = #line) {
        let named = app.buttons.matching(NSPredicate(format: "label == %@", label))
        for attempt in 0..<10 {
            if let usable = named.allElementsBoundByIndex.last(where: { $0.exists && $0.isHittable && $0.isEnabled }) {
                usable.tap()
                return
            }
            if attempt < 9 { app.swipeUp() }
        }
        attachScreen("no usable button: \(label)")
        XCTFail("no usable button: \(label)", file: file, line: line)
    }

    /// Taps the button named `label` of the dialog whose message is `message`: the page behind a dialog keeps
    /// its own buttons, some of the same name, so the one just below the message is taken.
    func tapInDialog(_ label: String, message: String, file: StaticString = #filePath, line: UInt = #line) {
        let text = self.text(message)
        XCTAssertTrue(text.waitForExistence(timeout: 15), "the dialog shows: \(message)", file: file, line: line)
        let below = app.buttons.matching(NSPredicate(format: "label == %@", label)).allElementsBoundByIndex
            .filter { $0.exists && $0.frame.minY >= text.frame.maxY }
            .min { $0.frame.minY < $1.frame.minY }
        guard let button = below else {
            attachScreen("no \(label) in the dialog")
            XCTFail("no \(label) button in the dialog", file: file, line: line)
            return
        }
        button.tap()
    }

    /// Keeps the picture and the accessibility tree of the current screen with the test result.
    func attachScreen(_ name: String) {
        XCTContext.runActivity(named: name) { activity in
            let picture = XCTAttachment(screenshot: app.screenshot())
            picture.lifetime = .keepAlways
            activity.add(picture)
            let tree = XCTAttachment(string: app.debugDescription)
            tree.name = "tree"
            tree.lifetime = .keepAlways
            activity.add(tree)
        }
    }

    func back() {
        let bar = app.navigationBars.firstMatch
        if bar.buttons.firstMatch.waitForExistence(timeout: 5) { bar.buttons.firstMatch.tap() }
    }

    /// Back to Home through the bottom bar (a dated register has none: step back first).
    func home(file: StaticString = #filePath, line: UInt = #line) {
        let tab = button("الرئيسية")
        for _ in 0..<3 where !tab.waitForExistence(timeout: 3) { back() }
        XCTAssertTrue(tab.waitForExistence(timeout: 10), "the Home tab", file: file, line: line)
        tab.tap()
    }

    /// Opens a Home shortcut (its label may carry more than its name) and waits for its page name.
    func open(_ shortcut: String, file: StaticString = #filePath, line: UInt = #line) {
        home(file: file, line: line)
        // A shortcut's label may carry more than its name; another shortcut's name may begin with this one.
        let exact = button(shortcut)
        if exact.waitForExistence(timeout: 5) {
            tap(exact, "Home shortcut \(shortcut)", file: file, line: line)
            return
        }
        // The office home shows the school's blocks, not a link menu (017 FR-036): every area is on المدرسة
        // (033), whose filter opens every section.
        let school = button("المدرسة")
        if school.exists {
            school.tap()
            let filter = app.searchFields.firstMatch.exists ? app.searchFields.firstMatch : app.textFields.firstMatch
            type(shortcut, into: filter, file: file, line: line)
            let row = button(shortcut).exists ? button(shortcut) : button(startingWith: shortcut)
            tap(row, "School entry \(shortcut)", file: file, line: line)
            return
        }
        tap(button(startingWith: shortcut), "Home shortcut \(shortcut)", file: file, line: line)
    }

    func type(_ text: String, into field: XCUIElement, file: StaticString = #filePath, line: UInt = #line) {
        XCTAssertTrue(reveal(field), "no field", file: file, line: line)
        field.tap()
        field.typeText(text)
    }

    /// The average colour (red, green, blue) of the part of the screen in `area`, given as fractions of its size.
    func averageColor(in area: CGRect) -> [Int] {
        guard let image = app.screenshot().image.cgImage else { return [] }
        let width = CGFloat(image.width)
        let height = CGFloat(image.height)
        let box = CGRect(x: area.minX * width, y: area.minY * height, width: area.width * width, height: area.height * height)
        guard let part = image.cropping(to: box.integral) else { return [] }
        var pixel = [UInt8](repeating: 0, count: 4)
        let drawn = pixel.withUnsafeMutableBytes { buffer -> Bool in
            guard let context = CGContext(
                data: buffer.baseAddress, width: 1, height: 1, bitsPerComponent: 8, bytesPerRow: 4,
                space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
            ) else { return false }
            context.interpolationQuality = .medium
            context.draw(part, in: CGRect(x: 0, y: 0, width: 1, height: 1))
            return true
        }
        return drawn ? pixel.prefix(3).map(Int.init) : []
    }
}
