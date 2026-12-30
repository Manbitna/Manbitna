import SwiftUI

/// School page SessionCancellation (038; Android `sessioncancel/`), id = the session.
@MainActor
enum SessionCancelPages: PageArea {
    static func view(_ context: PageContext) -> AnyView? {
        guard context.route.page == .SessionCancellation, let id = context.route.id,
              let membershipId = context.app.context?.membershipId
        else { return nil }
        let service = LivePresenceService(api: context.app.api, membershipId: membershipId)
        let model = SessionCancelModel(service: service, sessionId: id, office: context.app.access?.office == true)
        return AnyView(SessionCancelView(model: model) { context.open(SchoolRoute(.PresenceGroup, id: $0)) })
    }
}

/// The confirmation: why, call the guardians, tell the families. Once cancelled: call the guardians, restore.
struct SessionCancelView: View {
    @State var model: SessionCancelModel
    let openGroup: (String) -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    private static let reasons: [(SessionCancelModel.Reason, String)] = [
        (.teacherAbsence, "session-cancel-why-teacher-absence"),
        (.schoolCircumstance, "session-cancel-why-school"),
        (.tooFewPupils, "session-cancel-why-few"),
        (.other, "session-cancel-why-other"),
    ]

    var body: some View {
        AbsenceScroll {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                if let p = model.preview {
                    Text(verbatim: p.sessionLabel).mbText(theme.type.heading).foregroundStyle(theme.colors.fg)
                        .accessibilityAddTraits(.isHeader)
                    if let teacher = p.teacherName { quiet(teacher) }
                }
                if let done = model.done { MbBanner(kind: .success, text: l10n.t(done)) }
                if let failure = model.failure { MbBanner(kind: .error, text: failure.userMessage(l10n)) }
                if let p = model.preview {
                    if p.canCancel { form(p) } else { after(p) }
                } else if model.failure == nil {
                    MbSkeleton(rows: 4)
                }
            }
            .padding(.horizontal, Tokens.Space.s4)
        }
        // A confirmation being filled in: no pull (028 FR-037).
        .mbLoad(owner: model, refreshable: false) { await model.load(); return model.failure == nil }
        .accessibilityIdentifier("session.cancel")
    }

    @ViewBuilder private func form(_ p: PresenceWire.SessionCancelPreview) -> some View {
        quiet(l10n.t("session-cancel-lead"))
        MbRadioGroup(
            legend: l10n.t(p.reasonRequired ? "session-cancel-why" : "session-cancel-why-optional"),
            options: Self.reasons.map { MbOption(id: $0.0.rawValue, label: l10n.t($0.1)) },
            selectedId: model.reason?.rawValue
        ) { model.reason = SessionCancelModel.Reason(rawValue: $0) }
        if model.reason == .other {
            MbTextArea(
                label: l10n.t("session-cancel-why-text"), text: $model.reasonText, maxChars: 280, help: l10n.t("session-cancel-why-hint")
            )
        }
        if let error = model.reasonError { MbBanner(kind: .error, text: l10n.t(error)) }
        if p.callOffered { PresenceCoverBlock(option: model.call) }
        if p.noticeOffered { notice(p) }
        if p.officeWillBeAlerted {
            MbBanner(kind: .warning, text: l10n.t("session-cancel-office-alert"))
        } else if !p.reasonRequired {
            quiet(l10n.t("session-cancel-extra-note"))
        }
        MbButton(l10n.t("session-cancel-confirm"), variant: .dangerFill, size: .wide, loading: model.busy) {
            Task { if let group = await model.cancel() { openGroup(group) } }
        }
        .accessibilityIdentifier("session.cancel.confirm")
    }

    @ViewBuilder private func notice(_ p: PresenceWire.SessionCancelPreview) -> some View {
        MbCheckbox(label: l10n.t("session-cancel-notify"), isOn: $model.notify)
        if model.notify {
            let count = digits.format(l10n.t("session-cancel-notify-count", p.guardianCount))
            quiet(p.callOffered ? "\(count) \(l10n.t("session-cancel-notify-once"))" : count)
            if let text = p.noticePreview {
                MbDetails(rows: [MbDetailRow(label: l10n.t("presence-app-message-preview"), value: text)])
            }
        }
    }

    @ViewBuilder private func after(_ p: PresenceWire.SessionCancelPreview) -> some View {
        if let refusal = p.refusal {
            Text(verbatim: refusal).mbText(theme.type.body).foregroundStyle(theme.colors.fg)
        }
        if let group = p.openPresenceGroupId {
            MbBanner(
                kind: .warning, text: l10n.t("session-restore-open-request"),
                actionLabel: l10n.t("session-restore-open-request-action"), onAction: { openGroup(group) }
            )
        }
        if p.canCallGuardians {
            quiet(l10n.t("session-cancel-call-lead"))
            PresenceCoverBlock(option: model.call, askable: false)
            MbButton(l10n.t("session-cancel-call"), size: .wide, loading: model.busy) {
                Task { if let group = await model.callGuardians() { openGroup(group) } }
            }
        }
        if p.canRestore {
            quiet(l10n.t("session-restore-body"))
            MbButton(l10n.t("session-restore-action"), variant: .secondary, size: .wide, loading: model.busy) {
                Task { await model.restore() }
            }
        }
    }

    private func quiet(_ text: String) -> some View {
        Text(verbatim: text).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
    }
}

/// What a lesson's own page offers (FR-052, FR-057, FR-059): cancel it, or after a cancellation call the guardians and
/// restore it. Nothing for whoever may do none of these, and nothing offline.
struct SessionCancelEntry: View {
    let context: PageContext
    let sessionId: String

    @State private var preview: PresenceWire.SessionCancelPreview?
    @Environment(\.l10n) private var l10n

    var body: some View {
        // A container that stays when there is nothing to offer, so the load runs.
        VStack(spacing: 0) {
            if let p = preview, let (key, variant) = Self.action(p) {
                MbButton(l10n.t(key), variant: variant, size: .wide) {
                    context.open(SchoolRoute(.SessionCancellation, id: sessionId))
                }
                .accessibilityIdentifier("session.cancel.open")
            }
        }
        .mbLoad(id: sessionId, name: "session-cancel") { () async -> Void in preview = await Self.load(context, sessionId) }
    }

    static func load(_ context: PageContext, _ sessionId: String) async -> PresenceWire.SessionCancelPreview? {
        guard let membershipId = context.app.context?.membershipId else { return nil }
        return try? await LivePresenceService(api: context.app.api, membershipId: membershipId).preview(sessionId)
    }

    /// On a register the item stays when the lesson cannot be cancelled any more: the page it opens says why (FR-052).
    static func menuAction(_ p: PresenceWire.SessionCancelPreview) -> (String, MbButtonVariant)? {
        action(p) ?? (p.refusal != nil ? ("session-cancel-action", .danger) : nil)
    }

    static func action(_ p: PresenceWire.SessionCancelPreview) -> (String, MbButtonVariant)? {
        if p.canCancel { return ("session-cancel-action", .danger) }
        if p.canCallGuardians { return ("session-cancel-call", .primary) }
        return p.canRestore ? ("session-restore-action", .secondary) : nil
    }
}

/// The same on a register: one item of the header's «⋮» (038 FR-052).
struct SessionCancelMenu: View {
    let context: PageContext
    let sessionId: String

    @State private var preview: PresenceWire.SessionCancelPreview?
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    var body: some View {
        // A container that stays when there is nothing to offer, so the load runs.
        VStack(spacing: 0) {
            if let p = preview, let (key, variant) = SessionCancelEntry.menuAction(p) {
                Menu {
                    Button(l10n.t(key), role: variant == .danger ? .destructive : nil) {
                        context.open(SchoolRoute(.SessionCancellation, id: sessionId))
                    }
                    .accessibilityIdentifier("session.cancel.open")
                } label: {
                    MbIconImage(name: "ellipsis-vertical", size: 21, color: theme.colors.onMain)
                        .frame(width: Tokens.Size.touchTarget, height: Tokens.Size.touchTarget)
                        .background(theme.colors.onMain.opacity(0.12), in: RoundedRectangle(cornerRadius: 14))
                        .contentShape(RoundedRectangle(cornerRadius: 14))
                }
                .accessibilityLabel(l10n.t("nav-more"))
                .accessibilityIdentifier("register-more")
            }
        }
        .mbLoad(id: sessionId, name: "session-cancel") { () async -> Void in preview = await SessionCancelEntry.load(context, sessionId) }
    }
}
