import Foundation

// What the tuition pages read and write (006; 017 FR-034, FR-035; parity P42 to P46). Amounts are integer minor
// units end to end. The pages and models only see these values; `LiveTuitionService` is the one place that knows
// the generated client, so tests script the service.

struct TuitionSummary: Equatable, Sendable {
    var outstanding: Int64
    var overdue: Int64
    var collectedThisMonth: Int64
    var overdueCharges: Int
    var overduePayers: Int
}

/// 006 `ChargeRow`.
struct TuitionChargeRow: Equatable, Sendable, Identifiable {
    var id: String
    var studentId: String
    var studentName: String
    var groupName: String?
    /// Nil in a guardian's view when the charge is billed to someone else.
    var payerId: String?
    var payerName: String?
    var description: String
    var periodMonth: String?
    var adjustedAmount: Int64
    var paidAmount: Int64
    var outstanding: Int64
    var overdueAmount: Int64
    var nextDueOn: String?
    /// `due`, `overdue`, `paid` or `waived`.
    var status: String
    /// The person «مراسلة» opens, the number and the reminder's text: absent when the viewer may not have them.
    var payerPersonId: String?
    var payerPhone: String?
    var reminder: String?
}

/// What a pupil's payers owe for them (006 FR-019).
struct TuitionStudentBalance: Equatable, Sendable {
    struct Payer: Equatable, Sendable, Identifiable {
        var payerId: String
        var payerName: String
        var id: String { payerId }
    }

    var outstanding: Int64
    var overdue: Int64
    var payers: [Payer]
}

struct TuitionInstalment: Equatable, Sendable {
    var amount: Int64
    var dueOn: String
}

struct TuitionAdjustment: Equatable, Sendable {
    /// `discount`, `waiver`, `cancellation` or `correction`.
    var kind: String
    var amount: Int64
    /// Left out of a guardian's view.
    var reason: String?
    var approvedBy: String?
}

struct TuitionAllocationLine: Equatable, Sendable {
    var paymentId: String
    var amount: Int64
    var receivedOn: String
}

/// 006 `Charge`: the row plus what a charge's page shows.
struct TuitionCharge: Equatable, Sendable, Identifiable {
    var row: TuitionChargeRow
    /// `tuition`, `opening_balance` or `other`.
    var kind: String?
    var amount: Int64?
    var instalments: [TuitionInstalment]
    var adjustments: [TuitionAdjustment]
    var allocations: [TuitionAllocationLine]

    var id: String { row.id }
}

/// 006 `Payment`: a payment, its reversal or a refund.
struct TuitionPayment: Equatable, Sendable, Identifiable {
    var id: String
    /// `payment`, `reversal` or `refund`.
    var kind: String
    var payerId: String
    var receivedOn: String
    /// `cash` or `transfer`.
    var method: String
    var reference: String?
    var amount: Int64
    var unapplied: Int64
    var reason: String?
    var reversesId: String?
    var reversedById: String?
    var replacesId: String?
    var allocations: [TuitionAllocation] = []

    var isReversed: Bool { reversedById != nil }

    /// The amount as the ledger counts it (006 FR-010): money out is negative, and so is a cancelled payment.
    func signed(in all: [TuitionPayment]) -> Int64 {
        switch kind {
        case "refund": -amount
        case "reversal": all.contains { $0.id == reversesId && $0.kind == "refund" } ? amount : -amount
        default: amount
        }
    }
}

/// 006 `Account`: a payer's charges, payments and credit.
struct TuitionAccount: Equatable, Sendable {
    var payerId: String
    var payerName: String
    var charged: Int64
    var paid: Int64
    var outstanding: Int64
    var overdue: Int64
    var credit: Int64
    var charges: [TuitionCharge]
    var payments: [TuitionPayment]
}

struct TuitionChargePage: Equatable, Sendable {
    var items: [TuitionChargeRow]
    var nextCursor: String?
}

/// The follow-up list's filters (006 FR-014). The default is the overdue ones, as on the web.
struct TuitionFilter: Hashable, Sendable {
    /// `due`, `overdue`, `paid`, `waived`; nil is every status.
    var status: String? = "overdue"
    var query = ""

    var trimmedQuery: String? {
        let text = query.trimmingCharacters(in: .whitespacesAndNewlines)
        return text.isEmpty ? nil : text
    }
}

struct TuitionAllocation: Equatable, Sendable {
    var chargeId: String
    var amount: Int64
}

struct NewTuitionPayment: Equatable, Sendable {
    var payerId: String
    /// `YYYY-MM-DD`.
    var receivedOn: String
    var method: String
    var reference: String?
    var amount: Int64
    var allocations: [TuitionAllocation]
    /// A reversed payment this one corrects.
    var replacesId: String?
    /// One per form (006 FR-018): sent again after a lost answer, the school records the payment once.
    var requestId: String
}

protocol TuitionService: Sendable {
    func summary() async throws(APIError) -> TuitionSummary
    func charges(filter: TuitionFilter, cursor: String?) async throws(APIError) -> TuitionChargePage
    func charge(id: String) async throws(APIError) -> TuitionCharge
    func account(payerId: String) async throws(APIError) -> TuitionAccount
    func recordPayment(_ payment: NewTuitionPayment) async throws(APIError) -> TuitionPayment
    func reverse(paymentId: String, reason: String) async throws(APIError) -> TuitionPayment
    /// Uses what is left of a payment on open charges.
    func allocate(paymentId: String, allocations: [TuitionAllocation]) async throws(APIError) -> TuitionPayment
    func studentBalance(studentId: String) async throws(APIError) -> TuitionStudentBalance
    /// The signed-in guardian's own payer account; nil when the guardian pays nothing (the school answers 404).
    func statement() async throws(APIError) -> TuitionAccount?
    func childCharges(studentId: String) async throws(APIError) -> [TuitionCharge]
    /// The PDF of a list of the desk or the statement (046 FR-023).
    func printList(_ list: TuitionList, state: MbDataViewState) async throws(APIError) -> Data
}

enum TuitionList: Equatable, Sendable {
    case payer(String)
    case charge(String)
    case statement
}

// MARK: - Allocation arithmetic (006 FR-007)

/// The pure rules of a payment's allocation lines, so they are tested without a screen.
enum PaymentAllocation {
    /// Spreads `amount` over the open charges, oldest due first; the rest stays credit. A charge keeps its
    /// own order when it has no due date (after the dated ones).
    static func spread(_ amount: Int64, over charges: [TuitionChargeRow]) -> [TuitionAllocation] {
        var left = amount
        var lines: [TuitionAllocation] = []
        let open = charges.filter { $0.outstanding > 0 }
        let ordered = open.enumerated().sorted { a, b in
            switch (a.element.nextDueOn, b.element.nextDueOn) {
            case let (x?, y?): x == y ? a.offset < b.offset : x < y
            case (_?, nil): true
            case (nil, _?): false
            default: a.offset < b.offset
            }
        }
        for (_, charge) in ordered where left > 0 {
            let part = min(left, charge.outstanding)
            lines.append(TuitionAllocation(chargeId: charge.id, amount: part))
            left -= part
        }
        return lines
    }

    /// The credit of `account` over its open charges, oldest due first: the lines of each payment that has some left.
    static func credit(of account: TuitionAccount) -> [(paymentId: String, lines: [TuitionAllocation])] {
        var credit = account.credit
        var charges = account.charges.map(\.row)
        var plan: [(paymentId: String, lines: [TuitionAllocation])] = []
        for payment in account.payments where payment.unapplied > 0 {
            let lines = spread(min(credit, payment.unapplied), over: charges)
            guard !lines.isEmpty else { continue }
            plan.append((payment.id, lines))
            for line in lines {
                credit -= line.amount
                if let index = charges.firstIndex(where: { $0.id == line.chargeId }) { charges[index].outstanding -= line.amount }
            }
        }
        return plan
    }

    enum Problem: Equatable, Sendable {
        /// The lines add up to more than the payment.
        case exceedsPayment
        /// A line is above what is still owed on its charge.
        case exceedsOutstanding(chargeId: String)
    }

    /// What is wrong with `lines`, nil when they are fine. The school checks the same again.
    static func problem(
        amount: Int64, lines: [TuitionAllocation], charges: [TuitionChargeRow]
    ) -> Problem? {
        var total: Int64 = 0
        for line in lines {
            total += line.amount
            if let charge = charges.first(where: { $0.id == line.chargeId }), line.amount > charge.outstanding {
                return .exceedsOutstanding(chargeId: line.chargeId)
            }
        }
        return total > amount ? .exceedsPayment : nil
    }

    /// What stays as credit after the lines.
    static func credit(amount: Int64, lines: [TuitionAllocation]) -> Int64 {
        amount - lines.reduce(0) { $0 + $1.amount }
    }
}
