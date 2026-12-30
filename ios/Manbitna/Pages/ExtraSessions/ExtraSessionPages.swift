import SwiftUI

/// School pages ExtraSessionForm, ExtraSessions, ExtraSessionTypes (039 R13). Route arguments: the form's `id` is
/// the session being edited, `relatedId` a group to prefill and lock, `date` the day to prefill; the list's `id`
/// is the session whose sheet opens.
@MainActor
enum ExtraSessionPages: PageArea {
    static func view(_ context: PageContext) -> AnyView? {
        let route = context.route
        switch route.page {
        case .ExtraSessionForm, .ExtraSessions, .ExtraSessionTypes: break
        default: return nil
        }
        guard let school = context.app.context else { return nil }
        let service = LiveExtraSessionsService(api: context.app.api, membershipId: school.membershipId)
        let monthNames = school.school.monthNames
        let office = context.app.access?.office ?? false

        switch route.page {
        case .ExtraSessionForm:
            let date = route.date.flatMap { LocalDate(iso: $0) } ?? (route.id == nil ? SchedDates.today(zone: school.school.timezone) : nil)
            let model = ExtraFormModel(service: service, office: office, editingId: route.id, groupId: route.relatedId, date: date)
            return AnyView(ExtraFormView(model: model, monthNames: monthNames, onBack: context.back, onOpen: context.open)
                .environment(\.schoolWeekendDays, context.app.weekendDays.map(Set.init)))
        case .ExtraSessions:
            return AnyView(ExtraListView(model: ExtraListModel(service: service, openId: route.id), source: LiveQueueSource(api: context.app.api, membershipId: school.membershipId), monthNames: monthNames, startView: route.relatedId, open: context.open))
        default:
            return AnyView(ExtraTypesView(model: ExtraTypesModel(service: service), source: LiveQueueSource(api: context.app.api, membershipId: school.membershipId)))
        }
    }
}
