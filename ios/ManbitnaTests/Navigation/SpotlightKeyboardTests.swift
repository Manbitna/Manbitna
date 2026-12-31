import SwiftUI
import Testing
import UIKit
@testable import Manbitna

/// 044 FR-003, T044: scrolling the results never takes focus back, and the field stays on screen.
@MainActor @Suite(.serialized) struct SpotlightKeyboardTests {
    private struct Fake: SpotlightService {
        func answer(_ step: SpotlightStep) async throws -> SpotlightAnswer {
            SpotlightAnswer(rows: (1...40).map { SpotlightRow(id: "r\($0)", title: "صف \($0)") }, total: 40)
        }
    }

    private func all<T: UIView>(_ type: T.Type, in view: UIView) -> [T] {
        (view as? T).map { [$0] } ?? [] + view.subviews.flatMap { all(type, in: $0) }
    }

    private func settle() async throws { try await Task.sleep(for: .milliseconds(700)) }

    @Test func scrollingResultsDoesNotReopenTheKeyboard() async throws {
        try await TestWindowLock.withWindow {
            let scene = try #require(UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.first)
            let window = UIWindow(windowScene: scene)
            window.rootViewController = UIHostingController(rootView: SpotlightView(
                model: SpotlightModel(service: Fake()), role: "director", allows: { _ in true }, open: { _ in }, notes: nil
            ))
            window.makeKeyAndVisible()
            defer { window.isHidden = true }
            _ = try await TestWindowLock.waitUntil { all(UITextField.self, in: window).first?.isFirstResponder == true }

            let field = try #require(all(UITextField.self, in: window).first)
            #expect(field.isFirstResponder, "opening search focuses the field")
            field.resignFirstResponder()
            _ = try await TestWindowLock.waitUntil { !all(UITextField.self, in: window).contains { $0.isFirstResponder } }
            let list = try #require(all(UIScrollView.self, in: window).max { $0.contentSize.height < $1.contentSize.height })

            for _ in 0..<2 {
                list.setContentOffset(CGPoint(x: 0, y: list.contentSize.height - list.bounds.height), animated: false)
                try await settle()
                let shown = all(UITextField.self, in: window).first
                #expect(shown.map { window.bounds.intersects($0.convert($0.bounds, to: window)) } == true, "the field stays on screen")
                list.setContentOffset(CGPoint(x: 0, y: -list.adjustedContentInset.top), animated: false)
                try await settle()
                #expect(!all(UITextField.self, in: window).contains { $0.isFirstResponder }, "scrolling reopened the keyboard")
            }
        }
    }
}
