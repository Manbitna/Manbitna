import Foundation
import Testing
import Demo010
import Tuition006
@testable import Manbitna

/// 006 (T094, T095): every operation the finance and statement pages call, against the demo school (its fee
/// schedules, six families behind, a reversal with its replacement, a credit and a refund). The write records
/// a payment in the finance officer's own demo copy and reverses it.
extension ContractTests {
    @Test func financeOfficerReadsTheFollowUp() async throws {
        let finance = try await ContractHarness.shared.demo(.financeOfficer)
        let service = LiveTuitionService(client: finance.api.tuition, membershipId: finance.membershipId)
        let summary = try await read("getTuitionSummary") { try await service.summary() }
        #expect(summary.outstanding >= summary.overdue && summary.overdue >= 0)
        let page = try await read("listCharges") { try await service.charges(filter: TuitionFilter(status: nil), cursor: nil) }
        let row = try #require(page.items.first)
        let overdue = try await read("listCharges(overdue)") { try await service.charges(filter: TuitionFilter(), cursor: nil) }
        #expect(overdue.items.allSatisfy { $0.status == "overdue" })
        let charge = try await read("getCharge") { try await service.charge(id: row.id) }
        #expect(charge.id == row.id)
        let payerId = try #require(row.payerId)
        let account = try await read("getPayerAccount") { try await service.account(payerId: payerId) }
        #expect(account.payerId == payerId)
        #expect(account.charges.contains { $0.id == row.id })
    }

    @Test func financeOfficerRecordsAndReversesAPayment() async throws {
        let finance = try await ContractHarness.shared.demo(.financeOfficer)
        let service = LiveTuitionService(client: finance.api.tuition, membershipId: finance.membershipId)
        let page = try await read("listCharges") { try await service.charges(filter: TuitionFilter(), cursor: nil) }
        let row = try #require(page.items.first { $0.payerId != nil && $0.outstanding > 0 })
        let payerId = try #require(row.payerId)
        let amount = min(row.outstanding, 1_000)
        let new = NewTuitionPayment(
            payerId: payerId, receivedOn: Self.isoDay(), method: "cash", reference: "contract-test", amount: amount,
            allocations: [TuitionAllocation(chargeId: row.id, amount: amount)], replacesId: nil, requestId: UUID().uuidString.lowercased()
        )
        let payment = try await read("recordPayment") { try await service.recordPayment(new) }
        // 006 FR-018: the retry of a lost answer is the same payment.
        let again = try await read("recordPayment again") { try await service.recordPayment(new) }
        #expect(again.id == payment.id)
        let account = try await read("getPayerAccount after") { try await service.account(payerId: payerId) }
        #expect(account.payments.filter { $0.reference == "contract-test" }.count == 1)
        let balance = try await read("getStudentBalance") { try await service.studentBalance(studentId: row.studentId) }
        #expect(balance.payers.contains { $0.payerId == payerId })
        #expect(payment.amount == amount && payment.kind == "payment")
        let reversal = try await read("reversePayment") {
            try await service.reverse(paymentId: payment.id, reason: "contract test")
        }
        #expect(reversal.kind == "reversal" && reversal.reversesId == payment.id)
        // Reversing twice is refused by the school, so a retry after a lost answer is safe.
        await #expect(throws: APIError.self) { try await service.reverse(paymentId: payment.id, reason: "again") }
    }

    @Test func guardianReadsTheStatement() async throws {
        let guardian = try await ContractHarness.shared.demo(.guardian)
        let service = LiveTuitionService(client: guardian.api.tuition, membershipId: guardian.membershipId)
        // The demo guardian may or may not pay: both are valid answers, a failure is not.
        let statement = try await read("getStatement") { try await service.statement() }
        if let statement { #expect(statement.charged >= 0 && statement.charges.allSatisfy { !$0.row.studentName.isEmpty }) }
        let children = try await read("listChildren") {
            try await guardian.api.workspace.listChildren(path: .init(membershipId: guardian.membershipId)).ok.body.json
        }
        let child = try #require(children.first)
        _ = try await read("listChildCharges") { try await service.childCharges(studentId: child.studentId) }
    }

    @Test func aTeacherIsRefusedTheFinanceDesk() async throws {
        let teacher = try await ContractHarness.shared.demo(.teacher)
        let service = LiveTuitionService(client: teacher.api.tuition, membershipId: teacher.membershipId)
        do {
            _ = try await service.summary()
            Issue.record("a teacher read the tuition summary")
        } catch {
            guard case .problem(let problem) = error else { throw error }
            #expect(problem.status == 403)
        }
    }
}
