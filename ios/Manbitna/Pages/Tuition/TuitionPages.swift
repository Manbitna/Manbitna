import SwiftUI

/// School pages Tuition, TuitionCharge, TuitionPayer, RecordPayment, ReversePayment and Statement (parity P42 to
/// P46; 017 FR-034, FR-035). Access is decided by `SchoolAccess` before a page is built and by the school on every
/// read (`ViewTuition`, `RecordTuition`, the payer link); nothing here widens it.
@MainActor
enum TuitionPages: PageArea {
    static func view(_ context: PageContext) -> AnyView? {
        let route = context.route
        switch route.page {
        case .Tuition, .TuitionCharge, .TuitionPayer, .RecordPayment, .ReversePayment, .Statement: break
        default: return nil
        }
        guard let membershipId = context.app.context?.membershipId else { return nil }
        let service = LiveTuitionService(client: context.app.api.tuition, membershipId: membershipId)
        let tuition = TuitionContext(context.app)
        let canRecord = context.app.access?.allows(.RecordPayment) ?? false
        let open = context.open
        let setting = AbsencePageSetting(context.app)
        switch route.page {
        case .Tuition:
            return AnyView(TuitionFollowUpList(
                source: LiveQueueSource(api: context.app.api, membershipId: membershipId), format: tuition,
                canRecord: canRecord, open: open
            ))
        case .TuitionCharge:
            guard let id = route.id else { return nil }
            return AnyView(TuitionChargeView(service: service, context: tuition, chargeId: id, canRecord: canRecord, open: open))
        case .TuitionPayer:
            guard let id = route.id else { return nil }
            return AnyView(TuitionAccountView(service: service, context: tuition, source: .payer(id), canRecord: canRecord, open: open))
        case .Statement:
            return AnyView(TuitionAccountView(service: service, context: tuition, source: .statement, canRecord: false, open: open))
        case .RecordPayment:
            guard let id = route.id else { return nil }
            let model = RecordPaymentModel(
                service: service, payerId: id, replacesId: route.relatedId, money: tuition.money,
                today: MbCalendarLogic.today(in: setting.zone), amount: route.prefill["amount"]
            )
            // After the payment the desk lands on the payer's account, which shows it.
            return AnyView(RecordPaymentView(model: model, context: tuition, setting: setting) { payerId in
                context.back()
                if route.relatedId == nil { open(SchoolRoute(.TuitionPayer, id: payerId)) }
            })
        case .ReversePayment:
            guard let id = route.id, let payerId = route.relatedId else { return nil }
            return AnyView(ReversePaymentView(
                model: ReversePaymentModel(service: service, payerId: payerId, paymentId: id), context: tuition,
                replace: { payer, payment in
                    context.back()
                    open(SchoolRoute(.RecordPayment, id: payer, relatedId: payment))
                },
                done: { context.back() }
            ))
        default:
            return nil
        }
    }
}
