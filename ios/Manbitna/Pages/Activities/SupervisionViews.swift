import Observation
import SwiftUI

// The supervisor's side of an activity (047 US4; Android `activities/Supervision.kt`): the Home cards and the
// activity with its reply and, once accepted, its pupils. The school re-checks the row at each read and reply.

/// The person's own supervisions. The last answer stays when a refresh fails.
@Observable @MainActor
final class SupervisionsModel {
    private(set) var items: [ActWire.Supervision] = []
    let service: any ActivitiesService

    init(service: any ActivitiesService) { self.service = service }

    func load() async {
        do throws(APIError) {
            let read = try await service.supervisions()
            if !Task.isCancelled { items = read }
        } catch {}
    }
}

@MainActor
private func dutyChip(_ s: ActWire.Supervision, _ l10n: L10n) -> MbDataChip {
    if s.state == "cancelled" { return MbDataChip(kind: .absent, label: l10n.t("activities-state-cancelled")) }
    return switch s.reply {
    case "accepted": MbDataChip(kind: .present, label: l10n.t("activities-duty-accepted"))
    case "declined": MbDataChip(kind: .absent, label: l10n.t("activities-duty-declined"))
    default: MbDataChip(kind: .unmarked, label: l10n.t("activities-duty-waiting"))
    }
}

@MainActor
private func dutyDay(_ iso: String, _ l10n: L10n, _ monthNames: String?, _ digits: SchoolDigits) -> String {
    LocalDate(iso: iso).map { formatSessionDay($0, language: l10n.language.rawValue, monthNames: monthNames, digits: digits) } ?? iso
}

/// The reply buttons the standing reply leaves, and why one could not be saved.
private struct SupervisionReplyButtons: View {
    let service: any ActivitiesService
    let supervision: ActWire.Supervision
    let done: () async -> Void

    @State private var sending = false
    @State private var failure: String?
    @Environment(\.l10n) private var l10n

    var body: some View {
        VStack(spacing: Tokens.Space.s2) {
            if let failure { MbBanner(kind: .error, text: failure) }
            MbButtonRow {
                if supervision.reply != "declined" {
                    MbButton(l10n.t("activities-duty-decline"), variant: .secondary, size: .wide, enabled: !sending) { Task { await say(false) } }
                }
                if supervision.reply != "accepted" {
                    MbButton(l10n.t("activities-duty-accept"), size: .wide, enabled: !sending) { Task { await say(true) } }
                }
            }
        }
    }

    private func say(_ accepted: Bool) async {
        sending = true
        defer { sending = false }
        do throws(APIError) {
            _ = try await service.reply(supervision.activityId, .init(clientId: UUID().uuidString.lowercased(), accepted: accepted))
            failure = nil
            await done()
        } catch {
            failure = activityFailure(error, l10n)
        }
    }
}

/// Home: one card per supervision until the day ends, with the reply while there is none.
struct SupervisionCards: View {
    let model: SupervisionsModel
    let monthNames: String?
    let open: (SchoolRoute) -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        ForEach(model.items, id: \.activityId) { s in
            VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                Button { open(SchoolRoute(.Supervision, id: s.activityId)) } label: {
                    HStack(spacing: Tokens.Space.s2) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(verbatim: l10n.t("activities-duty-title", s.name)).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                            Text(verbatim: [dutyDay(s.day, l10n, monthNames, digits), timeRange(s.starts, s.ends, digits), s.place]
                                .joined(separator: " · "))
                                .mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                        MbChevron()
                    }
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                let chip = dutyChip(s, l10n)
                MbStatusChip(kind: chip.kind, label: chip.label)
                if s.canReply && s.reply == "none" {
                    SupervisionReplyButtons(service: model.service, supervision: s) { await model.load() }
                }
            }
            .padding(.horizontal, Tokens.Space.s4)
            .padding(.vertical, 14)
            .frame(maxWidth: .infinity, alignment: .leading)
            .mbCard()
            .padding(.horizontal, Tokens.Space.s4)
            .accessibilityElement(children: .contain)
            .accessibilityIdentifier("home.supervision")
        }
    }
}

/// One supervision: the activity, the reply, and the pupils once accepted.
struct SupervisionPage: View {
    let service: any ActivitiesService
    let activityId: String
    let monthNames: String?

    @State private var supervision: ActWire.Supervision?
    @State private var saved = false
    @State private var failure: String?
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                if let failure { MbBanner(kind: .error, text: failure) }
                if let supervision { page(supervision) } else if failure == nil { MbSkeleton(rows: 4) }
            }
            .padding(Tokens.Space.s4)
        }
        .background(theme.colors.bg)
        .mbLoad { await load() }
    }

    @ViewBuilder private func page(_ s: ActWire.Supervision) -> some View {
        Text(verbatim: s.name).mbText(theme.type.title).foregroundStyle(theme.colors.fg)
        if saved { MbBanner(kind: .success, text: l10n.t("activities-duty-replied")) }
        MbDetails(rows: [
            MbDetailRow(label: l10n.t("activities-day"), value: dutyDay(s.day, l10n, monthNames, digits)),
            MbDetailRow(label: l10n.t("activities-time"), value: timeRange(s.starts, s.ends, digits), ltrValue: true),
            MbDetailRow(label: l10n.t("activities-place"), value: s.place),
            s.description.map { MbDetailRow(label: l10n.t("activities-description"), value: $0) },
            s.bring.map { MbDetailRow(label: l10n.t("activities-bring"), value: $0) },
        ].compactMap { $0 })
        if let reason = s.cancelReason { MbBanner(kind: .warning, text: l10n.t("activities-cancelled-banner", reason)) }
        let chip = dutyChip(s, l10n)
        MbStatusChip(kind: chip.kind, label: chip.label)
        if s.canReply {
            SupervisionReplyButtons(service: service, supervision: s) {
                saved = true
                await load()
            }
        }
        if let pupils = s.students {
            MbSectionHeader(text: l10n.t("activities-tab-students")).padding(.horizontal, -Tokens.Space.s4)
            if pupils.isEmpty { MbEmptyState(text: l10n.t("activities-no-students")) }
            ForEach(Array(pupils.enumerated()), id: \.offset) { _, pupil in
                let answer: MbDataChip = switch pupil.answer {
                case "agree": MbDataChip(kind: .present, label: l10n.t("activities-answer-agreed"))
                case "decline": MbDataChip(kind: .absent, label: l10n.t("activities-answer-declined"))
                case "none": MbDataChip(kind: .unmarked, label: l10n.t("activities-answer-none"))
                default: MbDataChip(kind: .neutral, label: l10n.t("activities-not-asked"))
                }
                MbListRow(
                    primary: pupil.name,
                    secondary: [pupil.group.isEmpty ? nil : pupil.group, pupil.note].compactMap { $0 }.joined(separator: " · "),
                    trailing: { MbStatusChip(kind: answer.kind, label: answer.label) }
                )
            }
        } else if s.canReply {
            Text(verbatim: l10n.t("activities-duty-after")).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
        }
    }

    private func load() async {
        do throws(APIError) {
            supervision = try await service.supervision(activityId)
            failure = nil
        } catch {
            // Gone (removed, past): what was shown must not stay.
            supervision = nil
            failure = error.userMessage(l10n)
        }
    }
}
