import Observation
import SwiftUI

// The guardian's side of an activity (047 US2; Android `activities/FamilyActivities.kt`): Home cards, the child's
// «الأنشطة» list and the invitation's own page. The school re-checks the guardian's link at each read and answer.

enum ActivityInvitation {
    /// The 005 child-item type of an invitation (047 research R1).
    static let itemType = "activity_invitation"

    static func route(noticeId: String) -> SchoolRoute { SchoolRoute(.ChildItem, id: noticeId, relatedId: itemType) }
}

extension ChildItem {
    var isActivity: Bool { itemType == ActivityInvitation.itemType }
}

/// The invitations of one list. The last answer stays when a refresh fails.
@Observable @MainActor
final class FamilyActivitiesModel {
    private(set) var items: [ActWire.FamilyActivity] = []
    private(set) var failure: APIError?
    let service: any ActivitiesService
    private let studentId: String?
    private let openOnly: Bool

    init(service: any ActivitiesService, studentId: String?, openOnly: Bool) {
        self.service = service
        self.studentId = studentId
        self.openOnly = openOnly
    }

    func load() async {
        do throws(APIError) {
            let read = try await service.invitations(studentId: studentId, openOnly: openOnly)
            guard !Task.isCancelled else { return }
            items = read
            failure = nil
        } catch {
            if !Task.isCancelled { failure = error }
        }
    }
}

@MainActor
private func invitationChip(_ a: ActWire.FamilyActivity, _ l10n: L10n) -> MbDataChip {
    if !a.consentRequired { return MbDataChip(kind: .neutral, label: l10n.t("activities-family-information")) }
    return switch a.answer {
    case "agree": MbDataChip(kind: .present, label: l10n.t("activities-family-agreed"))
    case "decline": MbDataChip(kind: .absent, label: l10n.t("activities-family-declined"))
    default: MbDataChip(kind: .unmarked, label: l10n.t("activities-family-waiting"))
    }
}

@MainActor
private func dayText(_ iso: String, _ l10n: L10n, _ monthNames: String?, _ digits: SchoolDigits) -> String {
    LocalDate(iso: iso).map { formatSessionDay($0, language: l10n.language.rawValue, monthNames: monthNames, digits: digits) } ?? iso
}

/// The two answers, and why one could not be saved. A card sends the note already written.
private struct FamilyAnswerButtons: View {
    let service: any ActivitiesService
    let noticeId: String
    let note: String
    let done: () async -> Void

    @State private var sending = false
    @State private var failure: String?
    @Environment(\.l10n) private var l10n

    var body: some View {
        VStack(spacing: Tokens.Space.s2) {
            if let failure { MbBanner(kind: .error, text: failure) }
            MbButtonRow {
                MbButton(l10n.t("activities-family-decline"), variant: .secondary, size: .wide, enabled: !sending) { Task { await say("decline") } }
                MbButton(l10n.t("activities-family-agree"), size: .wide, enabled: !sending) { Task { await say("agree") } }
            }
        }
    }

    private func say(_ answer: String) async {
        sending = true
        defer { sending = false }
        do throws(APIError) {
            _ = try await service.answer(noticeId: noticeId, .init(clientId: UUID().uuidString.lowercased(), answer: answer, note: note))
            failure = nil
            await done()
        } catch {
            failure = activityFailure(error, l10n)
        }
    }
}

extension ActWire.FamilyActivity {
    /// Still waits for this guardian's answer.
    var asks: Bool { canAnswer && answer == nil }
}

/// Home (012 FR-023, 005 FR-033): an invitation answered, or that asks for nothing, as one row.
struct FamilyActivityRows: View {
    let model: FamilyActivitiesModel
    let monthNames: String?
    let open: (SchoolRoute) -> Void

    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        let rows = model.items.filter { !$0.asks }
        if !rows.isEmpty {
            MbListCard {
                ForEach(rows, id: \.noticeId) { a in
                    let chip = invitationChip(a, l10n)
                    MbListRow(
                        primary: a.title, secondary: "\(a.childName) · \(dayText(a.day, l10n, monthNames, digits))",
                        showDivider: a.noticeId != rows.last?.noticeId,
                        onTap: { open(ActivityInvitation.route(noticeId: a.noticeId)) },
                        // Below the text: beside it the long answers are cut off.
                        below: AnyView(MbStatusChip(kind: chip.kind, label: chip.label)), leading: { EmptyView() }, trailing: { MbChevron() }
                    )
                    .accessibilityIdentifier("family.activity-answered")
                }
            }
            .padding(.horizontal, Tokens.Space.s4)
        }
    }
}

/// Home (FR-009): one card per invitation that waits for an answer, with its buttons.
struct FamilyActivityCards: View {
    let model: FamilyActivitiesModel
    let monthNames: String?
    let open: (SchoolRoute) -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        ForEach(model.items.filter(\.asks), id: \.noticeId) { a in
            VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                Button { open(ActivityInvitation.route(noticeId: a.noticeId)) } label: {
                    HStack(spacing: Tokens.Space.s2) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(verbatim: a.title).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                            Text(verbatim: [a.childName, dayText(a.day, l10n, monthNames, digits), timeRange(a.starts, a.ends, digits), a.place]
                                .filter { !$0.isEmpty }.joined(separator: " · "))
                                .mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                        MbChevron()
                    }
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                let chip = invitationChip(a, l10n)
                MbStatusChip(kind: chip.kind, label: chip.label)
                FamilyAnswerButtons(service: model.service, noticeId: a.noticeId, note: a.note ?? "") { await model.load() }
            }
            .padding(.horizontal, Tokens.Space.s4)
            .padding(.vertical, 14)
            .frame(maxWidth: .infinity, alignment: .leading)
            .mbCard()
            .padding(.horizontal, Tokens.Space.s4)
            .accessibilityElement(children: .contain)
            .accessibilityIdentifier("family.activity")
        }
    }
}

/// The child's page «الأنشطة»: every invitation of this child, past ones included.
struct ChildActivitiesSection: View {
    let model: FamilyActivitiesModel
    let monthNames: String?
    let open: (SchoolRoute) -> Void

    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        if !model.items.isEmpty {
            VStack(alignment: .leading, spacing: 0) {
                MbSectionHeader(text: l10n.t("activities-family-title"))
                ForEach(model.items, id: \.noticeId) { a in
                    let chip = invitationChip(a, l10n)
                    MbListRow(
                        primary: a.name,
                        secondary: "\(dayText(a.day, l10n, monthNames, digits)) · \(timeRange(a.starts, a.ends, digits))",
                        showDivider: a.noticeId != model.items.last?.noticeId,
                        onTap: { open(ActivityInvitation.route(noticeId: a.noticeId)) },
                        // Below the text: beside it the long answers are cut off.
                        below: AnyView(MbStatusChip(kind: chip.kind, label: chip.label)),
                        leading: { EmptyView() },
                        trailing: { EmptyView() }
                    )
                    .accessibilityIdentifier("family.activity-row")
                }
            }
        }
    }
}

/// The invitation: the day, what to bring, the deadline, and the answer with its note.
struct FamilyActivityPage: View {
    let service: any ActivitiesService
    let noticeId: String
    let monthNames: String?

    @State private var activity: ActWire.FamilyActivity?
    @State private var missing = false
    @State private var note = ""
    @State private var saved = false
    /// 047 FR-032: an answered invitation asks again only when the person wants to change the answer.
    @State private var changing = false
    @State private var failure: String?
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                if let failure { MbBanner(kind: .error, text: failure) }
                if let activity {
                    page(activity)
                } else if missing {
                    MbEmptyState(text: l10n.t("inbox-no-longer-available"))
                } else if failure == nil {
                    MbSkeleton(rows: 4)
                }
            }
            .padding(Tokens.Space.s4)
        }
        .background(theme.colors.bg)
        .mbLoad { await load() }
    }

    @ViewBuilder private func page(_ a: ActWire.FamilyActivity) -> some View {
        Text(verbatim: a.name).mbText(theme.type.title).foregroundStyle(theme.colors.fg)
        if saved { MbBanner(kind: .success, text: l10n.t("activities-family-answered")) }
        MbDetails(rows: [
            MbDetailRow(label: l10n.t("activities-family-child"), value: a.childName),
            MbDetailRow(label: l10n.t("activities-day"), value: dayText(a.day, l10n, monthNames, digits)),
            MbDetailRow(label: l10n.t("activities-time"), value: timeRange(a.starts, a.ends, digits), ltrValue: true),
            MbDetailRow(label: l10n.t("activities-place"), value: a.place),
            a.description.map { MbDetailRow(label: l10n.t("activities-description"), value: $0) },
            a.bring.map { MbDetailRow(label: l10n.t("activities-bring"), value: $0) },
        ].compactMap { $0 })
        let chip = invitationChip(a, l10n)
        MbStatusChip(kind: chip.kind, label: chip.label)
        if let reason = a.cancelReason { MbBanner(kind: .warning, text: l10n.t("activities-cancelled-banner", reason)) }
        if a.consentRequired && a.cancelReason == nil {
            let until = !a.canAnswer
                ? l10n.t("activities-family-closed")
                : a.replyBy.map { l10n.t("activities-family-deadline", dayText($0, l10n, monthNames, digits)) } ?? l10n.t("activities-family-open-until")
            Text(verbatim: until).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
        }
        if a.canAnswer && (a.answer == nil || changing) {
            Text(verbatim: l10n.t("activities-family-question", a.childName)).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
            MbTextArea(label: l10n.t("activities-family-note"), text: $note, maxChars: 280)
            FamilyAnswerButtons(service: service, noticeId: a.noticeId, note: note) {
                saved = true
                await load()
                changing = false
            }
        } else {
            if let said = a.note { Text(verbatim: said).mbText(theme.type.body).foregroundStyle(theme.colors.fg) }
            if a.canAnswer {
                MbButton(l10n.t("activities-family-change"), variant: .secondary, size: .wide) { (saved, changing) = (false, true) }
                    .accessibilityIdentifier("family.activity.change")
            }
        }
    }

    private func load() async {
        do throws(APIError) {
            let found = try await service.invitations(studentId: nil, openOnly: false).first { $0.noticeId == noticeId }
            if activity == nil { note = found?.note ?? "" }
            activity = found
            missing = found == nil
            failure = nil
        } catch {
            failure = error.userMessage(l10n)
        }
    }
}
