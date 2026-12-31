import SwiftUI
import Testing
import UIKit
@testable import Manbitna

/// 006 US3, 028 FR-036: after a payment is reversed and the right one recorded, the account and the follow-up list
/// under the closed screens hold the new payment (issue 166, item 3).
@MainActor @Suite(.serialized) struct TuitionReloadTests {
    @Observable final class Shell {
        var navigation = SchoolNavigation(scope: "test").push(SchoolRoute(.Tuition)).push(SchoolRoute(.TuitionPayer, id: "p"))
    }

    /// The follow-up list's school: counts the reads.
    private final class Desk: QueueSource, @unchecked Sendable {
        var reads = 0
        func page(_ path: String, query: [(String, String)]) async throws(APIError) -> Data {
            await MainActor.run { reads += 1 }
            return Data(#"{"items":[]}"#.utf8)
        }
        func post(_ path: String, json: Data?) async throws(APIError) -> Data { Data() }
    }

    private struct Root: View {
        @Bindable var shell: Shell
        let desk: Desk
        let school: ScriptedTuition
        let context = TuitionContext(money: SchoolMoney(minorUnits: 2, currency: "DZD", digits: SchoolDigits(arabicIndic: false)), monthNames: nil)

        var body: some View {
            NavigationStack(path: $shell.navigation.path) {
                Text(verbatim: "home").navigationDestination(for: SchoolEntry.self) { page($0.route) }
            }
            .mbTheme(paletteId: nil, styleId: nil, appearance: .light)
            .appLanguage(.ar)
        }

        private func page(_ route: SchoolRoute) -> AnyView {
            switch route.page {
            case .Tuition: AnyView(TuitionFollowUpList(source: desk, format: context, canRecord: true, open: { _ in }))
            case .TuitionPayer: AnyView(TuitionAccountView(service: school, context: context, source: .payer("p"), canRecord: true, open: { _ in }))
            default: AnyView(Text(verbatim: route.page.rawValue))
            }
        }
    }

    private func settle() async throws { try await Task.sleep(for: .milliseconds(900)) }

    private func payment(_ id: String, kind: String = "payment", reverses: String? = nil) -> TuitionPayment {
        TuitionPayment(
            id: id, kind: kind, payerId: "p", receivedOn: "2026-12-12", method: "cash", reference: nil, amount: 1_000, unapplied: 0,
            reason: nil, reversesId: reverses, reversedById: nil, replacesId: nil
        )
    }

    @Test func theAccountAndTheListAreReadAgainAfterACorrection() async throws {
        try await TestWindowLock.withWindow {
            var account = TuitionAccount(
                payerId: "p", payerName: "ولي", charged: 0, paid: 0, outstanding: 0, overdue: 0, credit: 0, charges: [], payments: [payment("old")]
            )
            let (shell, desk) = (Shell(), Desk())
            let school = ScriptedTuition(account: account, recordResult: .success(payment("new")))
            let scene = try #require(UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.first)
            let window = UIWindow(windowScene: scene)
            window.rootViewController = UIHostingController(rootView: Root(shell: shell, desk: desk, school: school))
            window.makeKeyAndVisible()
            defer { window.isHidden = true }
            _ = try await TestWindowLock.waitUntil { school.accountReads.last == ["old"] }
            #expect(school.accountReads.last == ["old"])

            shell.navigation = shell.navigation.push(SchoolRoute(.ReversePayment, id: "old", relatedId: "p"))
            try await settle()
            // «إلغاء وتسجيل الدفعة الصحيحة»: the reversal is accepted, and its screen gives way to the payment's.
            let reversal = ReversePaymentModel(service: school, payerId: "p", paymentId: "old")
            reversal.reason = "خطأ في المبلغ"
            account.payments = [payment("reversal", kind: "reversal", reverses: "old"), payment("old")]
            school.account = account
            await reversal.reverse()
            shell.navigation = shell.navigation.pop()
            shell.navigation = shell.navigation.push(SchoolRoute(.RecordPayment, id: "p", relatedId: "old"))
            try await settle()

            let form = RecordPaymentModel(
                service: ScriptedTuition(account: account, recordResult: .success(payment("new"))), payerId: "p", replacesId: "old",
                money: SchoolMoney(minorUnits: 2, currency: "DZD", digits: SchoolDigits(arabicIndic: false)), today: LocalDate(year: 2026, month: 12, day: 12)!
            )
            await form.load()
            let listReads = desk.reads
            account.payments.insert(payment("new"), at: 0)
            school.account = account
            await form.save()
            shell.navigation = shell.navigation.pop()
            _ = try await TestWindowLock.waitUntil { school.accountReads.last == ["new", "reversal", "old"] }
            #expect(school.accountReads.last == ["new", "reversal", "old"], "the account shows the new payment")
            shell.navigation = shell.navigation.pop()
            _ = try await TestWindowLock.waitUntil { desk.reads > listReads }
            #expect(desk.reads > listReads, "so does the overdue list")
        }
    }
}
