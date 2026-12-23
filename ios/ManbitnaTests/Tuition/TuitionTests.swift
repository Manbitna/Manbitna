import Foundation
import Testing
@testable import Manbitna

/// 017 FR-034, FR-035: money in integers, the allocation rules, the access table and the payment form's
/// protection against sending a payment twice.
@Suite("Tuition")
struct TuitionTests {
    private let dinar = SchoolMoney(minorUnits: 2, currency: "DZD", digits: SchoolDigits(arabicIndic: false))
    private let arabic = SchoolMoney(minorUnits: 2, currency: "DZD", digits: SchoolDigits(arabicIndic: true))
    private let kuwait = SchoolMoney(minorUnits: 3, currency: "KWD", digits: SchoolDigits(arabicIndic: false))
    private let yen = SchoolMoney(minorUnits: 0, currency: "JPY", digits: SchoolDigits(arabicIndic: false))

    // MARK: Money

    @Test func parsesTheMajorUnitWithoutFloatingPoint() {
        #expect(dinar.parse("1250") == 125_000)
        #expect(dinar.parse("1250.5") == 125_050)
        #expect(dinar.parse("0.07") == 7)
        #expect(dinar.parse("1250,50") == 125_050)
        #expect(dinar.parse("١٢٥٠٫٥٠") == 125_050)
        #expect(kuwait.parse("1.234") == 1_234)
        #expect(yen.parse("500") == 500)
        // 0.1 + 0.2 style traps: never rounded, digits stay exact.
        #expect(dinar.parse("19.99") == 1_999)
        #expect(dinar.parse("90071992547409.93") == 9_007_199_254_740_993)
    }

    @Test func refusesWhatIsNotAnAmount() {
        for text in ["", " ", "abc", "-5", "0", "0.00", "1.234", "1..2", "1.2.3", "٫", "12e3", "99999999999999999999"] {
            #expect(dinar.parse(text) == nil, "\(text)")
        }
        #expect(yen.parse("5.5") == nil)
    }

    @Test func printsEveryDigitOfTheMinorUnit() {
        #expect(dinar.number(125_050) == "1\u{202F}250.50")
        #expect(dinar.number(7) == "0.07")
        #expect(dinar.number(-125_000) == "-1\u{202F}250.00")
        #expect(kuwait.number(1_234) == "1.234")
        #expect(yen.number(500) == "500")
        #expect(arabic.number(125_050) == "١\u{202F}٢٥٠٫٥٠")
        #expect(dinar.number(Int64.min).hasPrefix("-"))
    }

    @Test func aTextRoundTripsThroughTheFieldText() {
        for minor: Int64 in [1, 99, 100, 125_050, 9_007_199_254_740_993] {
            #expect(dinar.parse(dinar.fieldText(minor)) == minor)
        }
    }

    @Test func theUsualDecimalsOfACode() {
        #expect(SchoolMoney.usualMinorUnits("DZD") == 2)
        #expect(SchoolMoney.usualMinorUnits("TND") == 3)
        #expect(SchoolMoney.usualMinorUnits("JPY") == 0)
    }

    // MARK: Allocation

    private func row(_ id: String, outstanding: Int64, due: String?) -> TuitionChargeRow {
        TuitionChargeRow(
            id: id, studentId: "s", studentName: "n", groupName: nil, payerId: "p", payerName: "p", description: "d",
            periodMonth: nil, adjustedAmount: outstanding, paidAmount: 0, outstanding: outstanding, overdueAmount: 0,
            nextDueOn: due, status: "due"
        )
    }

    @Test func spreadsOldestDueFirstAndKeepsTheRestAsCredit() {
        let charges = [row("c", outstanding: 500, due: "2026-12-05"), row("a", outstanding: 300, due: "2026-10-05"),
                       row("b", outstanding: 300, due: "2026-11-05"), row("z", outstanding: 0, due: "2026-09-05")]
        let lines = PaymentAllocation.spread(700, over: charges)
        #expect(lines == [TuitionAllocation(chargeId: "a", amount: 300), TuitionAllocation(chargeId: "b", amount: 300),
                          TuitionAllocation(chargeId: "c", amount: 100)])
        #expect(PaymentAllocation.credit(amount: 700, lines: lines) == 0)
        let more = PaymentAllocation.spread(2_000, over: charges)
        #expect(PaymentAllocation.credit(amount: 2_000, lines: more) == 900)
    }

    @Test func refusesLinesAboveThePaymentOrWhatIsOwed() {
        let charges = [row("a", outstanding: 300, due: nil)]
        #expect(PaymentAllocation.problem(amount: 300, lines: [.init(chargeId: "a", amount: 300)], charges: charges) == nil)
        #expect(PaymentAllocation.problem(amount: 500, lines: [.init(chargeId: "a", amount: 301)], charges: charges) == .exceedsOutstanding(chargeId: "a"))
        #expect(PaymentAllocation.problem(amount: 100, lines: [.init(chargeId: "a", amount: 200)], charges: [row("a", outstanding: 500, due: nil)]) == .exceedsPayment)
    }

    // MARK: Access (006 research R8)

    @Test func onlyFinanceCapableRolesWithTheGrantOpenTuition() {
        let pages: [SchoolPage] = [.Tuition, .TuitionCharge, .TuitionPayer, .RecordPayment, .ReversePayment]
        for role in ["director", "administrator", "finance_officer"] {
            let granted = SchoolAccess(role: role, permissions: ["tuition"])
            let plain = SchoolAccess(role: role, permissions: ["manage_roles"])
            for page in pages {
                #expect(granted.allows(page), "\(role) with tuition opens \(page)")
                #expect(!plain.allows(page), "\(role) without tuition is refused \(page)")
            }
        }
        for role in ["teacher", "guardian", "student"] {
            for page in pages { #expect(!SchoolAccess(role: role, permissions: ["tuition"]).allows(page)) }
        }
        #expect(SchoolAccess(role: "guardian", permissions: []).allows(.Statement))
        #expect(!SchoolAccess(role: "finance_officer", permissions: ["tuition"]).allows(.Statement))
        #expect(!SchoolAccess(role: "teacher", permissions: []).allows(.Statement))
    }

    @Test func routesNeedTheirArguments() {
        #expect(!SchoolRoute(.TuitionPayer).hasRequiredArguments)
        #expect(SchoolRoute(.TuitionPayer, id: "p").hasRequiredArguments)
        #expect(!SchoolRoute(.ReversePayment, id: "x").hasRequiredArguments)
        #expect(SchoolRoute(.ReversePayment, id: "x", relatedId: "p").hasRequiredArguments)
        #expect(SchoolRoute(.Tuition).hasRequiredArguments)
    }

    // MARK: The payment form never sends a payment twice

    private func account(payments: [TuitionPayment] = []) -> TuitionAccount {
        TuitionAccount(
            payerId: "p", payerName: "ولي", charged: 1_000, paid: 0, outstanding: 1_000, overdue: 0, credit: 0,
            charges: [TuitionCharge(row: row("c1", outstanding: 1_000, due: "2026-12-05"), kind: "tuition", amount: 1_000,
                                    instalments: [], adjustments: [], allocations: [])],
            payments: payments
        )
    }

    private func payment(id: String, amount: Int64, on day: String) -> TuitionPayment {
        TuitionPayment(id: id, kind: "payment", payerId: "p", receivedOn: day, method: "cash", reference: nil, amount: amount, unapplied: 0, reason: nil, reversesId: nil, reversedById: nil, replacesId: nil)
    }

    @MainActor private func model(_ service: ScriptedTuition) -> RecordPaymentModel {
        RecordPaymentModel(
            service: service, payerId: "p", replacesId: nil, money: dinar, today: LocalDate(year: 2026, month: 12, day: 12)!
        )
    }

    @Test @MainActor func aLostAnswerBlocksASecondSendUntilTheAccountIsRead() async {
        let service = ScriptedTuition(account: account(), recordResult: .failure(.transport(.timeout)))
        let form = model(service)
        await form.load()
        form.amountText = "10"
        form.spread()
        await form.save()
        #expect(form.phase == .uncertain)
        await form.save()
        #expect(service.recorded.count == 1, "a second tap sends nothing")
        // The payment did reach the school: the account shows it, so the form is done, not free to send again.
        service.account = account(payments: [payment(id: "new", amount: 1_000, on: "2026-12-12")])
        await form.checkAccount()
        #expect(form.phase == .saved(payment(id: "new", amount: 1_000, on: "2026-12-12")))
        #expect(service.recorded.count == 1)
    }

    @Test @MainActor func aLostAnswerThatNeverArrivedMayBeSentAgain() async {
        let service = ScriptedTuition(account: account(), recordResult: .failure(.transport(.offline)))
        let form = model(service)
        await form.load()
        form.amountText = "10"
        await form.save()
        #expect(form.phase == .uncertain)
        await form.checkAccount()
        #expect(form.phase == .idle)
        service.recordResult = .success(payment(id: "new", amount: 1_000, on: "2026-12-12"))
        await form.save()
        #expect(service.recorded.count == 2)
        #expect(form.phase == .saved(payment(id: "new", amount: 1_000, on: "2026-12-12")))
    }

    @Test @MainActor func anInvalidFormSendsNothing() async {
        let service = ScriptedTuition(account: account(), recordResult: .failure(.transport(.timeout)))
        let form = model(service)
        await form.load()
        form.amountText = "abc"
        await form.save()
        #expect(service.recorded.isEmpty)
        #expect(form.errors.amount == "problem-amount-invalid")
        form.amountText = "5"
        form.lineTexts["c1"] = "6"
        await form.save()
        #expect(service.recorded.isEmpty)
        #expect(form.errors.allocations == "problem-allocation-exceeds-payment")
    }

    /// 044 FR-016: a Spotlight amount fills the field in major units and records nothing by itself.
    @Test @MainActor func aSpotlightAmountFillsTheFieldOnly() async {
        let service = ScriptedTuition(account: account(), recordResult: .failure(.transport(.timeout)))
        let form = RecordPaymentModel(
            service: service, payerId: "p", replacesId: nil, money: dinar, today: LocalDate(year: 2026, month: 12, day: 12)!, amount: "5000"
        )
        await form.load()
        #expect(form.amountText == "5000" && form.amount == 500_000)
        #expect(form.phase == .idle && service.recorded.isEmpty)
    }

    @Test @MainActor func aCorrectionStartsFromTheReversedPayment() async {
        var original = payment(id: "old", amount: 1_000, on: "2026-12-01")
        original.reference = "VIR-1"
        original.method = "transfer"
        original.allocations = [TuitionAllocation(chargeId: "c1", amount: 1_000)]
        let service = ScriptedTuition(account: account(payments: [original]), recordResult: .failure(.transport(.timeout)))
        let form = RecordPaymentModel(service: service, payerId: "p", replacesId: "old", money: dinar, today: LocalDate(year: 2026, month: 12, day: 12)!)
        await form.load()
        #expect(form.amountText == "10.00")
        #expect(form.method == "transfer")
        #expect(form.referenceText == "VIR-1")
        #expect(form.lineTexts["c1"] == "10.00")
        #expect(form.draft()?.replacesId == "old")
    }

    @Test @MainActor func aGuardianWhoPaysNothingHasNoStatement() async {
        let service = ScriptedTuition(account: nil, recordResult: .failure(.transport(.timeout)))
        let model = TuitionAccountModel(service: service, source: .statement)
        await model.load()
        #expect(model.hasNoStatement)
        #expect(model.problem == nil)
    }
}

/// A school that answers what the test scripts.
final class ScriptedTuition: TuitionService, @unchecked Sendable {
    private let lock = NSLock()
    private var _account: TuitionAccount?
    private var _result: Result<TuitionPayment, APIError>
    private var _recorded: [NewTuitionPayment] = []

    init(account: TuitionAccount?, recordResult: Result<TuitionPayment, APIError>) {
        _account = account
        _result = recordResult
    }

    var account: TuitionAccount? {
        get { lock.withLock { _account } }
        set { lock.withLock { _account = newValue } }
    }
    var recordResult: Result<TuitionPayment, APIError> {
        get { lock.withLock { _result } }
        set { lock.withLock { _result = newValue } }
    }
    var recorded: [NewTuitionPayment] { lock.withLock { _recorded } }

    func summary() async throws(APIError) -> TuitionSummary {
        TuitionSummary(outstanding: 0, overdue: 0, collectedThisMonth: 0, overdueCharges: 0, overduePayers: 0)
    }
    func charges(filter: TuitionFilter, cursor: String?) async throws(APIError) -> TuitionChargePage {
        TuitionChargePage(items: [], nextCursor: nil)
    }
    func charge(id: String) async throws(APIError) -> TuitionCharge { throw .transport(.offline) }
    func account(payerId: String) async throws(APIError) -> TuitionAccount {
        guard let account else { throw .transport(.offline) }
        return account
    }
    func recordPayment(_ payment: NewTuitionPayment) async throws(APIError) -> TuitionPayment {
        lock.withLock { _recorded.append(payment) }
        return try recordResult.get()
    }
    func reverse(paymentId: String, reason: String) async throws(APIError) -> TuitionPayment { try recordResult.get() }
    func statement() async throws(APIError) -> TuitionAccount? { account }
    func childCharges(studentId: String) async throws(APIError) -> [TuitionCharge] { [] }
    func printList(_ list: TuitionList, state: MbDataViewState) async throws(APIError) -> Data { Data() }
}
