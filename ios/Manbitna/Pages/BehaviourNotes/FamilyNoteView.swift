import SwiftUI

// 040 behaviour notes US2/US5 (FR-014 to FR-017, FR-028, FR-029): the `behaviour_note` renderer of the 005
// child-specific item. The copy comes from 040 (`getFamilyBehaviourNote`, by the item's notice id); opening,
// acknowledging and the private reply stay 005's item operations (`NoticeModel`, `startThread`). Opening is
// recorded only while the note is on screen and is never an acknowledgement.

enum BehaviourFamily {
    /// The 005 item type 040 registers.
    static let itemType = "behaviour_note"

    static func isNote(_ item: ChildItem) -> Bool { item.itemType == itemType }
}

/// The family's copy: kind, motives worded for the child, text, author and date; the direction's word when it
/// forwarded the note; «تصحيح مهم» with the first version; the withdrawal line with its reason. Only this child.
struct FamilyCopyCard: View {
    let copy: BehaviourWire.FamilyCopy
    /// The sent date as the school writes it; nil in a preview of a note not sent yet.
    var date: String?

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    var body: some View {
        let colors = theme.colors
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            MbChipFlowLayout(spacing: Tokens.Space.s2, lineSpacing: Tokens.Space.s2) {
                BehaviourKindChip(kind: copy.kind, label: copy.kindLabel)
                if copy.corrected == true {
                    MbStatusChip(kind: .neutral, label: l10n.t("behaviour-family-corrected"), showsIcon: false)
                        .accessibilityIdentifier("behaviour.family.corrected")
                }
            }
            if let reason = copy.withdrawnReason {
                MbBanner(kind: .info, text: [BehaviourWords.withdrawn(role: copy.withdrawnByRole, gender: copy.withdrawnByGender?.rawValue, l10n), reason]
                    .joined(separator: ": "))
                    .accessibilityIdentifier("behaviour.family.withdrawn")
            } else {
                motivesAndText(copy.motiveLabels, copy.text)
                if let word = copy.directionWord, !word.isEmpty {
                    Text(verbatim: l10n.t("behaviour-family-direction-word")).mbText(theme.type.small).foregroundStyle(colors.fg2)
                    Text(verbatim: word).mbText(theme.type.body).foregroundStyle(colors.fg)
                }
                if copy.corrected == true, let first = copy.versions?.min(by: { $0.version < $1.version }) {
                    Text(verbatim: l10n.t("behaviour-family-history")).mbText(theme.type.small).foregroundStyle(colors.fg2)
                        .accessibilityAddTraits(.isHeader)
                    motivesAndText(first.motiveLabels, first.text).opacity(0.75)
                }
            }
            Text(verbatim: [BehaviourWords.signedBy(copy.authorName, role: copy.authorRole, gender: copy.authorGender?.rawValue, l10n), date]
                .compactMap { $0 }.joined(separator: " · "))
                .mbText(theme.type.small).foregroundStyle(colors.fg2)
        }
        .padding(Tokens.Space.s4)
        .frame(maxWidth: .infinity, alignment: .leading)
        .mbCard()
    }

    @ViewBuilder private func motivesAndText(_ motives: [String], _ text: String?) -> some View {
        if !motives.isEmpty {
            MbChipFlowLayout(spacing: Tokens.Space.s2, lineSpacing: Tokens.Space.s2) {
                ForEach(Array(motives.enumerated()), id: \.offset) { _, label in
                    MbStatusChip(kind: .neutral, label: label, showsIcon: false)
                }
            }
        }
        if let text, !text.isEmpty {
            Text(verbatim: text).mbText(theme.type.body).foregroundStyle(theme.colors.fg)
                .frame(maxWidth: .infinity, alignment: .leading)
        }
    }
}

/// The item's page over Home: the copy, «أؤكّد الاطّلاع» and «ردّ خاص» (005 item endpoints).
struct FamilyNoteView: View {
    let env: InboxEnv
    let service: BehaviourService
    let noticeId: String
    let monthNames: String?
    let onThread: (String) -> Void

    @State private var notice: NoticeModel
    @State private var copy: BehaviourWire.FamilyCopy?
    @State private var failure: APIError?
    @State private var appeared = false
    @State private var replyBody = ""
    @Environment(\.scenePhase) private var scenePhase
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    init(env: InboxEnv, service: BehaviourService, noticeId: String, monthNames: String?, onThread: @escaping (String) -> Void) {
        self.env = env
        self.service = service
        self.noticeId = noticeId
        self.monthNames = monthNames
        self.onThread = onThread
        _notice = State(initialValue: NoticeModel(id: noticeId, service: env.service, onFailure: env.onFailure))
    }

    private var showing: Bool { appeared && scenePhase == .active && copy != nil }

    var body: some View {
        // «ملاحظة عن إلياس», as in the approved mockup; the section's title until the note has loaded.
        InboxPage(title: copy.map { l10n.t("behaviour-detail-title", $0.studentName) } ?? l10n.t("behaviour-family-title")) {
            if let failure, copy == nil {
                MbBanner(kind: .error, text: failure.userMessage(l10n), actionLabel: l10n.t("sync-retry"), onAction: { Task { await load() } })
            }
            if let copy {
                FamilyCopyCard(copy: copy, date: BehaviourWords.day(copy.sentAt, zone: env.timezone, monthNames: monthNames, l10n: l10n, digits: digits))
                    .accessibilityIdentifier("behaviour.family.copy")
                if copy.withdrawnReason == nil, let detail = notice.detail {
                    InboxFeedback(actions: notice.actions, showsSpinner: !detail.canAcknowledge)
                    if detail.canAcknowledge {
                        MbButton(l10n.t("behaviour-family-acknowledge"), size: .wide, loading: notice.actions.busy) {
                            Task { await notice.acknowledge() }
                        }
                        .accessibilityIdentifier("behaviour.family.acknowledge")
                    } else if detail.item.state == .acknowledged {
                        MbStatusChip(kind: .neutral, label: l10n.t("behaviour-family-acknowledged"))
                    }
                    reply(detail)
                }
            } else if failure == nil {
                MbSkeleton(rows: 3)
            }
        }
        .mbLoad { await load(); return failure == nil }
        .onAppear { appeared = true }
        .onDisappear { appeared = false }
        .task(id: showing) { await notice.setDisplayed(showing) }
    }

    private func load() async {
        do throws(APIError) {
            copy = try await service.familyNote(itemId: noticeId)
            failure = nil
        } catch {
            failure = error
            env.onFailure(error)
        }
        await notice.reload()
    }

    /// «ردّ خاص»: a private thread with the note's author about this child (005 notice reply).
    @ViewBuilder private func reply(_ detail: InboxSchemas.NoticeDetail) -> some View {
        if !detail.replyChildren.isEmpty || detail.canReplyToOfficeWithoutChild {
            // The item is about one child: the reply is about that child.
            let child = detail.replyChildren.first?.id
            // FR-042: the conversation goes on where it is, instead of an empty form.
            if let thread = detail.thread(about: child) {
                MbButton(l10n.t("inbox-open-thread"), variant: .secondary, size: .wide) { onThread(thread) }
                    .accessibilityIdentifier("behaviour.family.thread")
            } else {
            InboxHeading(text: l10n.t("behaviour-family-reply"))
            MbTextArea(label: l10n.t("inbox-post"), text: $replyBody, maxChars: 4000, enabled: !notice.actions.busy)
            MbButton(
                l10n.t("inbox-send"), variant: .secondary, size: .wide,
                enabled: !notice.actions.busy && !replyBody.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
            ) {
                let input = InboxSchemas.ThreadInput(kind: .noticeReply, noticeId: noticeId, childId: child, body: replyBody)
                Task {
                    guard let thread = await notice.reply(input) else { return }
                    replyBody = ""
                    onThread(thread)
                }
            }
            .accessibilityIdentifier("behaviour.family.reply")
            }
        }
    }
}
