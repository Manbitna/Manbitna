import Foundation
import OpenAPIRuntime
import Tuition006

private typealias Wire = Tuition006.Components.Schemas

/// The school's tuition API (006), read and written through the generated client. Every amount stays an
/// integer. The server decides access (`ViewTuition`, `RecordTuition`, the payer link); nothing here widens it.
struct LiveTuitionService: TuitionService {
    let client: Tuition006.Client
    let membershipId: String

    func summary() async throws(APIError) -> TuitionSummary {
        let wire = try await API.run {
            try await client.getTuitionSummary(path: .init(membershipId: membershipId)).ok.body.json
        }
        return TuitionSummary(
            outstanding: wire.outstanding, overdue: wire.overdue, collectedThisMonth: wire.collectedThisMonth,
            overdueCharges: wire.overdueCharges, overduePayers: wire.overduePayers
        )
    }

    func charges(filter: TuitionFilter, cursor: String?) async throws(APIError) -> TuitionChargePage {
        let status = filter.status.flatMap(Operations.ListCharges.Input.Query.StatusPayload.init(rawValue:))
        let wire = try await API.run {
            try await client.listCharges(
                path: .init(membershipId: membershipId),
                query: .init(status: status, q: filter.trimmedQuery, cursor: cursor)
            ).ok.body.json
        }
        return TuitionChargePage(items: wire.items.map(TuitionChargeRow.init), nextCursor: wire.nextCursor)
    }

    func charge(id: String) async throws(APIError) -> TuitionCharge {
        let wire = try await API.run {
            try await client.getCharge(path: .init(membershipId: membershipId, chargeId: id)).ok.body.json
        }
        return TuitionCharge(wire)
    }

    func account(payerId: String) async throws(APIError) -> TuitionAccount {
        let wire = try await API.run {
            try await client.getPayerAccount(path: .init(membershipId: membershipId, payerId: payerId)).ok.body.json
        }
        return TuitionAccount(wire)
    }

    func recordPayment(_ payment: NewTuitionPayment) async throws(APIError) -> TuitionPayment {
        guard let method = Wire.Method(rawValue: payment.method) else { throw .transport(.unrecognized) }
        let wire = try await API.run {
            try await client.recordPayment(
                path: .init(membershipId: membershipId),
                body: .json(.init(
                    payerId: payment.payerId, receivedOn: payment.receivedOn, method: method,
                    reference: payment.reference, amount: payment.amount,
                    allocations: payment.allocations.map { .init(chargeId: $0.chargeId, amount: $0.amount) },
                    replacesId: payment.replacesId, requestId: payment.requestId
                ))
            ).created.body.json
        }
        return TuitionPayment(wire)
    }

    func reverse(paymentId: String, reason: String) async throws(APIError) -> TuitionPayment {
        let wire = try await API.run {
            try await client.reversePayment(
                path: .init(membershipId: membershipId, paymentId: paymentId), body: .json(.init(reason: reason))
            ).created.body.json
        }
        return TuitionPayment(wire)
    }

    func allocate(paymentId: String, allocations: [TuitionAllocation]) async throws(APIError) -> TuitionPayment {
        let wire = try await API.run {
            try await client.allocatePayment(
                path: .init(membershipId: membershipId, paymentId: paymentId),
                body: .json(allocations.map { .init(chargeId: $0.chargeId, amount: $0.amount) })
            ).created.body.json
        }
        return TuitionPayment(wire)
    }

    func studentBalance(studentId: String) async throws(APIError) -> TuitionStudentBalance {
        let wire = try await API.run {
            try await client.getStudentBalance(path: .init(membershipId: membershipId, studentId: studentId)).ok.body.json
        }
        return TuitionStudentBalance(
            outstanding: wire.outstanding, overdue: wire.overdue,
            payers: wire.payers.map { .init(payerId: $0.payerId, payerName: $0.payerName) }
        )
    }

    func statement() async throws(APIError) -> TuitionAccount? {
        do {
            let wire = try await API.run {
                try await client.getStatement(path: .init(membershipId: membershipId)).ok.body.json
            }
            return TuitionAccount(wire)
        } catch {
            // 006 FR-012: a guardian who pays nothing has no statement; that is not a failure.
            if case .problem(let problem) = error, problem.status == 404 { return nil }
            throw error
        }
    }

    func printList(_ list: TuitionList, state: MbDataViewState) async throws(APIError) -> Data {
        let body = Wire.ListPrint(
            view: state.view, q: state.q.isEmpty ? nil : state.q, sort: state.sort,
            title: state.title.isEmpty ? nil : state.title,
            filters: .init(additionalProperties: state.filters), ids: Array(state.ids), all: state.all
        )
        return try await API.run {
            let pdf = switch list {
            case .payer(let id):
                try await client.printPayerAccount(path: .init(membershipId: membershipId, payerId: id), body: .json(body)).ok.body.pdf
            case .charge(let id):
                try await client.printCharge(path: .init(membershipId: membershipId, chargeId: id), body: .json(body)).ok.body.pdf
            case .statement:
                try await client.printStatement(path: .init(membershipId: membershipId), body: .json(body)).ok.body.pdf
            }
            return try await Data(collecting: pdf, upTo: 16 << 20)
        }
    }

    func childCharges(studentId: String) async throws(APIError) -> [TuitionCharge] {
        let wire = try await API.run {
            try await client.listChildCharges(path: .init(membershipId: membershipId, studentId: studentId)).ok.body.json
        }
        return wire.map(TuitionCharge.init)
    }
}

// MARK: - Wire to values

private extension TuitionChargeRow {
    init(_ wire: Wire.ChargeRow) {
        self.init(
            id: wire.id, studentId: wire.studentId, studentName: wire.studentName, groupName: wire.groupName,
            payerId: wire.payerId, payerName: wire.payerName, description: wire.description,
            periodMonth: wire.periodMonth, adjustedAmount: wire.adjustedAmount, paidAmount: wire.paidAmount,
            outstanding: wire.outstanding, overdueAmount: wire.overdueAmount, nextDueOn: wire.nextDueOn,
            status: wire.status.rawValue, payerPersonId: wire.payerPersonId, payerPhone: wire.payerPhone, reminder: wire.reminder
        )
    }
}

private extension TuitionCharge {
    init(_ wire: Wire.Charge) {
        let detail = wire.value2
        self.init(
            row: TuitionChargeRow(wire.value1), kind: detail.kind?.rawValue, amount: detail.amount,
            instalments: (detail.instalments ?? []).map { TuitionInstalment(amount: $0.amount, dueOn: $0.dueOn) },
            adjustments: (detail.adjustments ?? []).map {
                TuitionAdjustment(kind: $0.kind.rawValue, amount: $0.amount, reason: $0.reason, approvedBy: $0.approvedBy)
            },
            allocations: (detail.allocations ?? []).map {
                TuitionAllocationLine(paymentId: $0.paymentId, amount: $0.amount, receivedOn: $0.receivedOn)
            }
        )
    }
}

private extension TuitionPayment {
    init(_ wire: Wire.Payment) {
        self.init(
            id: wire.id, kind: wire.kind.rawValue, payerId: wire.payerId, receivedOn: wire.receivedOn,
            method: wire.method.rawValue, reference: wire.reference, amount: wire.amount, unapplied: wire.unapplied,
            reason: wire.reason, reversesId: wire.reversesId, reversedById: wire.reversedById, replacesId: wire.replacesId,
            allocations: (wire.allocations ?? []).map { TuitionAllocation(chargeId: $0.chargeId, amount: $0.amount) }
        )
    }
}

private extension TuitionAccount {
    init(_ wire: Wire.Account) {
        self.init(
            payerId: wire.payerId, payerName: wire.payerName, charged: wire.charged, paid: wire.paid,
            outstanding: wire.outstanding, overdue: wire.overdue, credit: wire.credit,
            charges: wire.charges.map(TuitionCharge.init), payments: wire.payments.map(TuitionPayment.init)
        )
    }
}
