import Foundation
import Observation

// State holders of the tuition pages (017 FR-034, FR-035). One request at a time per action; a failure is kept for
// the page, never thrown to it. A payment is never sent twice: while one is on its way the form cannot send
// another, and when the answer is lost the form asks the account before it allows a second try.

/// Rises when a payment was recorded or reversed, or credit used. The account and the lists under the closed form
/// load again on it: when one form replaces another on the stack, SwiftUI lets the pages below appear at once and
/// says nothing when they are really shown again, so `mbLoad` alone kept what they read in between (issue 166).
@MainActor @Observable
final class TuitionChanges {
    static let shared = TuitionChanges()
    private(set) var count = 0
    func bump() { count += 1 }
}

// MARK: - A charge (P43)

@Observable @MainActor
final class TuitionChargeModel {
    private(set) var loaded = false
    private(set) var charge: TuitionCharge?
    private(set) var problem: APIError?

    private let service: any TuitionService
    private let chargeId: String

    init(service: any TuitionService, chargeId: String) {
        self.service = service
        self.chargeId = chargeId
    }

    func load() async {
        problem = nil
        defer { loaded = true }
        do throws(APIError) {
            charge = try await service.charge(id: chargeId)
        } catch {
            problem = error
        }
    }
}

// MARK: - A payer's account (P44, P46)

@Observable @MainActor
final class TuitionAccountModel {
    private(set) var loaded = false
    private(set) var account: TuitionAccount?
    private(set) var problem: APIError?
    private(set) var allocating = false

    /// `payer`: a finance desk reading one payer. `statement`: the guardian's own account.
    enum Source: Equatable, Sendable {
        case payer(String)
        case statement
    }

    let source: Source
    private let service: any TuitionService

    init(service: any TuitionService, source: Source) {
        self.service = service
        self.source = source
    }

    /// Uses the payer's credit on their open charges. The school refuses a line above what is left, so a second try
    /// after a lost answer cannot use the credit twice.
    func allocateCredit() async -> Bool {
        guard let account, !allocating else { return false }
        allocating = true
        defer { allocating = false }
        problem = nil
        do throws(APIError) {
            for step in PaymentAllocation.credit(of: account) {
                _ = try await service.allocate(paymentId: step.paymentId, allocations: step.lines)
            }
            TuitionChanges.shared.bump()
            return true
        } catch {
            await load()
            problem = error
            return false
        }
    }

    /// True once the guardian's statement answered "nothing to show" (no payer link, no charge, no payment).
    var hasNoStatement: Bool { loaded && problem == nil && account == nil }

    func load() async {
        problem = nil
        defer { loaded = true }
        do throws(APIError) {
            switch source {
            case .payer(let id): account = try await service.account(payerId: id)
            case .statement: account = try await service.statement()
            }
        } catch {
            problem = error
        }
    }
}

// MARK: - Recording a payment (P45, 006 FR-006, FR-007)

@Observable @MainActor
final class RecordPaymentModel {
    enum Phase: Equatable, Sendable {
        case idle
        case saving
        case saved(TuitionPayment)
        /// The answer was lost: the payment may or may not be in the account. Nothing is sent again until
        /// the account is read.
        case uncertain
    }

    /// What is wrong with the form, as fluent ids (`tuition-error-…`) or the school's own words.
    struct Errors: Equatable, Sendable {
        var amount: String?
        var date: String?
        var allocations: String?
        var reference: String?
    }

    private(set) var loaded = false
    private(set) var account: TuitionAccount?
    private(set) var problem: APIError?
    private(set) var phase = Phase.idle
    private(set) var errors = Errors()
    /// A refusal of the school that the form cannot tell by field (a code the screen words).
    private(set) var refusal: APIProblem?
    /// The school holds this form's payment already, with other content: a try whose answer was lost did arrive.
    private(set) var repeated = false
    /// Money would stay as credit while an open charge could take it: the person confirms it or goes back (FR-007).
    var askingCredit = false

    var amountText = ""
    var date: LocalDate
    var method = "cash"
    var referenceText = ""
    /// Allocation texts by charge id, in the school's major unit.
    var lineTexts: [String: String] = [:]

    let payerId: String
    let replacesId: String?
    let money: SchoolMoney
    private let service: any TuitionService
    private var knownPaymentIds: Set<String> = []
    private let requestId = UUID().uuidString.lowercased()
    private var answerLost = false

    /// `amount` is a Spotlight amount (044 FR-016): major units as the person typed them, Western digits. It only
    /// fills the field; the payment is recorded by the form's own confirmation.
    init(service: any TuitionService, payerId: String, replacesId: String?, money: SchoolMoney, today: LocalDate, amount: String? = nil) {
        self.service = service
        self.payerId = payerId
        self.replacesId = replacesId
        self.money = money
        date = today
        amountText = amount ?? ""
    }

    /// The charges this payer may still pay: every charge of the account with something owed.
    var openCharges: [TuitionChargeRow] {
        (account?.charges ?? []).map(\.row).filter { $0.outstanding > 0 }
    }

    var amount: Int64? { money.parse(amountText) }

    /// What the lines add up to, and what stays as credit.
    var allocations: [TuitionAllocation] {
        openCharges.compactMap { charge in
            guard let text = lineTexts[charge.id], !text.isEmpty, let value = money.parse(text) else { return nil }
            return TuitionAllocation(chargeId: charge.id, amount: value)
        }
    }

    var credit: Int64? {
        amount.map { PaymentAllocation.credit(amount: $0, lines: allocations) }
    }

    /// Something is typed that is not an amount: said at once, since the button stays off.
    var amountInvalid: Bool { !amountText.isEmpty && amount == nil }

    var openTotal: Int64 { openCharges.reduce(0) { $0 + $1.outstanding } }

    private var leavesOpenCharge: Bool {
        guard let credit, credit > 0 else { return false }
        let lines = Dictionary(allocations.map { ($0.chargeId, $0.amount) }, uniquingKeysWith: +)
        return openCharges.contains { $0.outstanding > lines[$0.id, default: 0] }
    }

    var canSave: Bool { phase == .idle && account != nil }

    func load() async {
        problem = nil
        defer { loaded = true }
        do throws(APIError) {
            let read = try await service.account(payerId: payerId)
            account = read
            knownPaymentIds = Set(read.payments.map(\.id))
            if let replacesId, amountText.isEmpty, let original = read.payments.first(where: { $0.id == replacesId }) {
                prefill(from: original)
            }
            if lineTexts.isEmpty { spread() }
        } catch {
            problem = error
        }
    }

    /// A correction starts from the payment it replaces (006 US3): its amount, method, reference and lines.
    private func prefill(from original: TuitionPayment) {
        amountText = money.fieldText(original.amount)
        method = original.method
        referenceText = original.reference ?? ""
        for line in original.allocations { lineTexts[line.chargeId] = money.fieldText(line.amount) }
    }

    /// The person typed an amount: it fills the lines, oldest due first. Lines changed by hand stay until the amount
    /// changes again (FR-007).
    func type(amount text: String) {
        guard text != amountText else { return }
        amountText = text
        spread()
    }

    func payAll() { type(amount: money.fieldText(openTotal)) }

    /// The amount over the open charges, oldest due first; without an amount the lines are empty.
    func spread() {
        lineTexts = [:]
        guard let amount else { return }
        for line in PaymentAllocation.spread(amount, over: openCharges) {
            lineTexts[line.chargeId] = money.fieldText(line.amount)
        }
    }

    /// Checks the form as the school will. Nil when it is ready to send.
    func draft() -> NewTuitionPayment? {
        var found = Errors()
        let value = amount
        if value == nil { found.amount = "problem-amount-invalid" }
        let isoDate = Self.iso(date)
        let lines = allocations
        // A typed line that is not an amount is an error, not a blank.
        let typed = lineTexts.filter { !$0.value.isEmpty }
        if typed.contains(where: { money.parse($0.value) == nil }) { found.allocations = "problem-amount-invalid" }
        if let value, found.allocations == nil {
            switch PaymentAllocation.problem(amount: value, lines: lines, charges: openCharges) {
            case .exceedsPayment?: found.allocations = "problem-allocation-exceeds-payment"
            case .exceedsOutstanding?: found.allocations = "problem-allocation-exceeds-outstanding"
            case nil: break
            }
        }
        if referenceText.count > 80 { found.reference = "tuition-error-reference" }
        errors = found
        guard let value, found == Errors() else { return nil }
        let reference = referenceText.trimmingCharacters(in: .whitespacesAndNewlines)
        return NewTuitionPayment(
            payerId: payerId, receivedOn: isoDate, method: method, reference: reference.isEmpty ? nil : reference,
            amount: value, allocations: lines, replacesId: replacesId, requestId: requestId
        )
    }

    /// Sends the payment once. A second tap while it is on its way does nothing, and after a lost answer the
    /// payment is sent again only once the account has been read (`checkAccount`).
    func save(keepCredit: Bool = false) async {
        guard phase == .idle, let payment = draft() else { return }
        if leavesOpenCharge && !keepCredit {
            askingCredit = true
            return
        }
        phase = .saving
        refusal = nil
        do throws(APIError) {
            finish(try await service.recordPayment(payment))
        } catch {
            switch error {
            case .problem(let problem):
                refusal = problem
                repeated = answerLost && problem.code == "validation_failed"
                if problem.status >= 500 { noteLostAnswer() }
                errors.amount = problem.errors?["amount"]
                phase = .idle
            case .transport:
                noteLostAnswer()
                phase = .uncertain
            case .unauthenticated:
                phase = .idle
            }
        }
    }

    /// The payment may be recorded all the same: the account is read again when the person goes back to it.
    private func noteLostAnswer() {
        answerLost = true
        TuitionChanges.shared.bump()
    }

    private func finish(_ payment: TuitionPayment) {
        TuitionChanges.shared.bump()
        phase = .saved(payment)
    }

    /// After a lost answer: reads the account. A payment of this amount, day and method that was not there
    /// before is the one that was sent; otherwise the form is free to send again.
    func checkAccount() async {
        guard phase == .uncertain else { return }
        do throws(APIError) {
            let read = try await service.account(payerId: payerId)
            account = read
            let day = Self.iso(date)
            if let found = read.payments.first(where: {
                !knownPaymentIds.contains($0.id) && $0.kind == "payment" && $0.amount == amount
                    && $0.receivedOn == day && $0.method == method
            }) {
                finish(found)
            } else {
                phase = .idle
            }
        } catch {
            problem = error
        }
    }

    static func iso(_ date: LocalDate) -> String {
        String(format: "%04d-%02d-%02d", date.year, date.month, date.day)
    }
}

// MARK: - Reversing a payment (P45, 006 FR-010)

@Observable @MainActor
final class ReversePaymentModel {
    enum Phase: Equatable, Sendable {
        case idle, saving, done
    }

    private(set) var phase = Phase.idle
    private(set) var problem: APIError?
    /// The payer and the payment being reversed, named above the reason.
    private(set) var payerName: String?
    private(set) var payment: TuitionPayment?
    var reason = ""

    let payerId: String
    let paymentId: String
    private let service: any TuitionService

    init(service: any TuitionService, payerId: String, paymentId: String) {
        self.service = service
        self.payerId = payerId
        self.paymentId = paymentId
    }

    func load() async {
        problem = nil
        do throws(APIError) {
            let account = try await service.account(payerId: payerId)
            payerName = account.payerName
            payment = account.payments.first { $0.id == paymentId }
        } catch {
            problem = error
        }
    }

    /// 006: a reason of at least three characters.
    var reasonValid: Bool { reason.trimmingCharacters(in: .whitespacesAndNewlines).count >= 3 }

    func reverse() async {
        guard phase == .idle, reasonValid else { return }
        phase = .saving
        problem = nil
        do throws(APIError) {
            _ = try await service.reverse(paymentId: paymentId, reason: reason.trimmingCharacters(in: .whitespacesAndNewlines))
            TuitionChanges.shared.bump()
            phase = .done
        } catch {
            // Sending again is safe: a payment that is already reversed is refused (`already_reversed`).
            // It may have been reversed all the same, so the account under the page is read again.
            TuitionChanges.shared.bump()
            problem = error
            phase = .idle
        }
    }
}
