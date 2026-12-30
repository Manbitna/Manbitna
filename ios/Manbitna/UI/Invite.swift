import SwiftUI

// 057: the one invite of the app. Port of Android `ui/Invite.kt`.

/// Whether someone can sign in. The server sends it only to those who may invite.
struct InviteAccount: Equatable, Sendable {
    /// `account`, `sent`, `no_email` or `none`.
    var state: String
    var invitationId: String?
    /// The person's one kind, when there is one.
    var role: String?

    init?(state: String?, invitationId: String? = nil, role: String? = nil) {
        guard let state else { return nil }
        self.state = state
        self.invitationId = invitationId
        self.role = role
    }
}

/// Who a place invites, with what it knows about them. `role` is nil when the place cannot tell.
struct InviteTarget: Equatable, Sendable {
    let personId: String
    let name: String
    let account: InviteAccount
    var role: String?
}

struct InviteSeveral: Equatable, Sendable {
    let pupil: String
    let guardians: [InviteTarget]
}

/// What a row, a header or a record draws for one person: nothing for someone who may not invite.
struct InviteParts {
    var chip: MbDataChip?
    var button: MbDataAction?
    var menu: [MbDataAction] = []
}

let inviteRoles = ["director", "administrator", "teacher", "finance_officer", "guardian", "student"]

/// The permissions a role can hold (domain `Permission::applies_to`). The server refuses the rest.
func inviteGrants(for role: String) -> [String] {
    let office = role == "director" || role == "administrator"
    let finance = office || role == "finance_officer"
    let staff = role != "guardian" && role != "student"
    return [
        ("manage_roles", office), ("tuition", finance), ("salary_visibility", finance),
        ("contact_visibility", staff), ("cover_announcements", role == "teacher"), ("card_scanning", staff),
    ].filter(\.1).map(\.0)
}

/// One tap with undo, and one form. Screens reload when `revision` moves. It needs a connection and queues nothing.
@MainActor @Observable
final class Inviter {
    private let service: any AdminService
    private(set) var revision = 0
    var form: InviteTarget?
    var canSubmitForm = false
    var submitFormAction: (() -> Void)?
    var failure: APIError?
    private(set) var loading = false
    let toast = MbToastState()
    /// 057 FR-010: many at once, over the whole app like the form.
    var bulk: BulkInvite?
    /// 057 FR-023: the guardians of one pupil when several can be invited: each one, or all.
    var several: InviteSeveral?

    init(service: any AdminService) { self.service = service }

    func inviteMany(_ whom: @escaping @MainActor () async throws -> InviteMany) { bulk = BulkInvite(service: service, whom: whom) }

    func closeBulk() {
        if bulk?.started == true { revision += 1 }
        bulk = nil
    }

    /// One guardian to invite: one tap. Several: a short list.
    func inviteGuardians(of pupil: String, _ guardians: [InviteTarget], _ l10n: L10n) {
        if guardians.count == 1 { tap(guardians[0], l10n) } else { several = InviteSeveral(pupil: pupil, guardians: guardians) }
    }

    /// One tap: the role's default permissions, no dates. Without a role or an email, the form asks.
    func tap(_ target: InviteTarget, _ l10n: L10n) {
        guard let role = target.role, target.account.state != "no_email" else {
            form = target
            return
        }
        Task { await send(target, role: role, l10n: l10n) }
    }

    func send(
        _ target: InviteTarget, role: String, grants: [String] = [], startsOn: String? = nil, endsOn: String? = nil,
        photo: String? = nil, newEmail: String? = nil, l10n: L10n
    ) async {
        var made: Admin.Invitation?
        await call { () async throws(APIError) in
            if let newEmail { _ = try await service.setEmail(personId: target.personId, email: newEmail) }
            made = try await service.invite(.init(
                personId: target.personId, role: role, grants: grants, startsOn: startsOn, endsOn: endsOn, photo: photo
            ))
        }
        guard let made else { return }
        form = nil
        announce(made, to: target.name, l10n)
    }

    private func announce(_ sent: Admin.Invitation, to name: String, _ l10n: L10n) {
        let message = l10n.t(sent.status == "queued" ? "invite-queued-to" : "invite-sent-to", name)
        // Undo cancels only what this tap made, never a colleague's earlier invitation.
        if sent.created {
            let id = sent.id
            toast.show(message, actionLabel: l10n.t("invite-undo")) { [weak self] in Task { await self?.cancel(id) } }
        } else {
            toast.show(message)
        }
    }

    func resend(_ invitationId: String, name: String, _ l10n: L10n) async {
        await call { () async throws(APIError) in
            let sent = try await service.resendInvitation(id: invitationId)
            toast.show(l10n.t(sent.status == "queued" ? "invite-queued-to" : "invite-sent-to", name))
        }
    }

    func cancel(_ invitationId: String) async {
        await call { () async throws(APIError) in
            _ = try await service.revokeInvitation(id: invitationId, reason: "cancelled by the inviter")
        }
    }

    private func call(_ work: () async throws(APIError) -> Void) async {
        guard !loading else { return }
        loading = true
        failure = nil
        do throws(APIError) {
            try await work()
            revision += 1
        } catch {
            failure = error
        }
        loading = false
    }

    func parts(_ personId: String, _ name: String, _ account: InviteAccount?, role: String?, _ l10n: L10n) -> InviteParts {
        guard let account else { return InviteParts() }
        let target = InviteTarget(personId: personId, name: name, account: account, role: role ?? account.role)
        switch account.state {
        case "sent":
            var menu: [MbDataAction] = []
            if let id = account.invitationId {
                menu = [
                    MbDataAction(label: l10n.t("invite-resend"), icon: "mail") { Task { await self.resend(id, name: name, l10n) } },
                    MbDataAction(label: l10n.t("invite-revoke"), icon: "circle-minus", danger: true) { Task { await self.cancel(id) } },
                ]
            }
            return InviteParts(chip: MbDataChip(kind: .late, label: l10n.t("invite-state-sent")), menu: menu)
        case "no_email":
            return InviteParts(
                chip: MbDataChip(kind: .neutral, label: l10n.t("invite-state-no-email")),
                button: MbDataAction(label: l10n.t("invite-action"), icon: "mail") { self.form = target }
            )
        case "none":
            return InviteParts(
                button: MbDataAction(label: l10n.t("invite-action"), icon: "mail") { self.tap(target, l10n) },
                menu: [MbDataAction(label: l10n.t("invite-more"), icon: "pencil") { self.form = target }]
            )
        default:
            return InviteParts()
        }
    }
}

extension EnvironmentValues {
    @Entry var inviter: Inviter?
}

/// A record's invite, inside the person's details card (057 FR-005; 048 amendment 2026-12-30).
struct InviteRecordAction: View {
    let personId: String
    let name: String
    let account: InviteAccount?
    var role: String?
    var asCardRow = true
    @Environment(\.inviter) private var inviter
    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme

    var body: some View {
        if let parts = inviter?.parts(personId, name, account, role: role, l10n), parts.button != nil || parts.chip != nil {
            if asCardRow {
                HStack(spacing: Tokens.Space.s2) {
                    HStack(spacing: Tokens.Space.s2) {
                        Text(verbatim: l10n.t("invite-account-column"))
                            .mbText(theme.type.small).fontWeight(.semibold)
                            .foregroundStyle(theme.colors.fg2)
                        if let chip = parts.chip {
                            MbStatusChip(kind: chip.kind, label: chip.label)
                        } else {
                            MbStatusChip(kind: .neutral, label: l10n.t("invite-state-none"))
                        }
                    }
                    Spacer(minLength: Tokens.Space.s2)
                    if let button = parts.button {
                        MbButton(l10n.t("invite-action"), variant: .tinted, icon: button.icon, action: button.action)
                            .fixedSize()
                    } else if let first = parts.menu.first {
                        MbButton(first.label, variant: .secondary, action: first.action).fixedSize()
                    }
                }
                .padding(.horizontal, Tokens.Space.s4)
                .padding(.vertical, Tokens.Space.s3)
            } else if let button = parts.button {
                MbButton(l10n.t("invite-record-action"), variant: .tinted, icon: button.icon, size: .wide, action: button.action)
            } else if let chip = parts.chip {
                VStack(alignment: .leading, spacing: Tokens.Space.s1) {
                    AdminText(text: chip.label, style: .body)
                    MbButtonRow {
                        ForEach(parts.menu, id: \.label) { MbButton($0.label, variant: .quiet, size: .wide, action: $0.action) }
                    }
                }
            }
        }
    }
}

/// The toast, a failure and the form, drawn once over the whole app.
struct InviteHost: ViewModifier {
    let inviter: Inviter?
    let setting: AbsencePageSetting
    @Environment(\.l10n) private var l10n

    // No branch around `content`: it would rebuild the whole shell when the inviter arrives.
    func body(content: Content) -> some View {
        content
            .environment(\.inviter, inviter)
            .overlay(alignment: .bottom) {
                if let inviter {
                    VStack {
                        if inviter.form == nil { AdminFailure(failure: inviter.failure, onClose: { inviter.failure = nil }) }
                        MbToastHost(state: inviter.toast)
                    }
                    .padding(Tokens.Space.s4)
                }
            }
            .mbBottomSheet(
                isPresented: Binding(get: { inviter?.form != nil }, set: { if !$0 { inviter?.form = nil; inviter?.failure = nil } })
            ) {
                if let inviter, let target = inviter.form { InviteSheet(inviter: inviter, target: target, setting: setting) }
            } footer: {
                if let inviter, let target = inviter.form {
                    MbSheetButtons(confirm: l10n.t("invite-submit"), loading: inviter.loading, enabled: inviter.canSubmitForm) {
                        inviter.submitFormAction?()
                    }
                }
            }
            .mbBottomSheet(
                isPresented: Binding(get: { inviter?.several != nil }, set: { if !$0 { inviter?.several = nil } }),
                title: l10n.t("invite-guardians-of", inviter?.several?.pupil ?? "")
            ) {
                if let inviter, let several = inviter.several { InviteSeveralList(inviter: inviter, several: several) }
            }
            .mbBottomSheetForm(isPresented: Binding(get: { inviter?.bulk != nil }, set: { if !$0 { inviter?.closeBulk() } }), title: nil) {
                if let inviter, let bulk = inviter.bulk { BulkInviteSheet(bulk: bulk) { inviter.closeBulk() } }
            }
    }
}

private struct InviteSeveralList: View {
    let inviter: Inviter
    let several: InviteSeveral
    @Environment(\.l10n) private var l10n

    var body: some View {
        VStack(spacing: 0) {
            ForEach(several.guardians, id: \.personId) { guardian in
                MbListRow(
                    primary: guardian.name, secondary: guardian.account.state == "no_email" ? l10n.t("invite-state-no-email") : nil,
                    onTap: { close { inviter.tap(guardian, l10n) } }
                )
            }
            MbListRow(primary: l10n.t("invite-guardians-all"), showDivider: false, onTap: {
                let ids = several.guardians.map(\.personId)
                close { inviter.inviteMany { .persons(ids) } }
            })
        }
        .padding(.bottom, Tokens.Space.s4)
    }

    /// The next sheet waits for this one to leave: two at once are refused by the system.
    private func close(then next: @escaping @MainActor () -> Void) {
        inviter.several = nil
        Task {
            try? await Task.sleep(for: .milliseconds(450))
            next()
        }
    }
}

private struct InviteSheet: View {
    let inviter: Inviter
    let target: InviteTarget
    let setting: AbsencePageSetting

    @State private var role: String
    @State private var email = ""
    @State private var more = false
    @State private var photo = ProfilePhotoDraft()
    @State private var grants: Set<String> = []
    @State private var startsOn: LocalDate?
    @State private var endsOn: LocalDate?
    @Environment(\.l10n) private var l10n

    init(inviter: Inviter, target: InviteTarget, setting: AbsencePageSetting) {
        self.inviter = inviter
        self.target = target
        self.setting = setting
        _role = State(initialValue: target.role ?? "teacher")
    }

    var body: some View {
        let needsEmail = target.account.state == "no_email"
        let backwards = adminEndsBeforeStart(start: startsOn, end: endsOn)
        let ready = !backwards && !photo.loading && (!needsEmail || !email.schedTrimmed.isEmpty)
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            AdminText(text: "\(l10n.t("invite-title")) · \(target.name)", style: .title)
            MbSelect(
                label: l10n.t("invite-role-label"),
                options: inviteRoles.map { MbOption(id: $0, label: AdminWords.role($0, l10n)) }, selectedId: role
            ) { role = $0 }
            if needsEmail { MbTextField(label: l10n.t("field-email"), text: $email, kind: .ltr) }
            MbListCard {
                MbListRow(
                    primary: l10n.t("invite-more"),
                    secondary: l10n.t("invite-more-note"),
                    showDivider: false,
                    onTap: { more.toggle() },
                    leading: { EmptyView() },
                    trailing: { MbIconImage(name: more ? "chevron-up" : "chevron-down", color: .secondary) }
                )
            }
            if more { options(backwards: backwards) }
            AdminFailure(failure: inviter.failure, onClose: { inviter.failure = nil })
        }
        .padding(Tokens.Space.s4)
        .onChange(of: ready, initial: true) { _, ok in
            inviter.canSubmitForm = ok
        }
        .onAppear {
            inviter.submitFormAction = {
                Task {
                    await inviter.send(
                        target, role: role, grants: inviteGrants(for: role).filter(grants.contains),
                        startsOn: startsOn?.absenceISO, endsOn: endsOn?.absenceISO,
                        photo: role == "guardian" ? nil : photo.jpeg, newEmail: needsEmail ? email.schedTrimmed : nil, l10n: l10n
                    )
                }
            }
        }
        .onChange(of: role) { syncSubmit() }
        .onChange(of: email) { syncSubmit() }
        .onChange(of: grants) { syncSubmit() }
        .onChange(of: startsOn) { syncSubmit() }
        .onChange(of: endsOn) { syncSubmit() }
        .onChange(of: photo.jpeg) { syncSubmit() }
    }

    private func syncSubmit() {
        let needsEmail = target.account.state == "no_email"
        inviter.submitFormAction = {
            Task {
                await inviter.send(
                    target, role: role, grants: inviteGrants(for: role).filter(grants.contains),
                    startsOn: startsOn?.absenceISO, endsOn: endsOn?.absenceISO,
                    photo: role == "guardian" ? nil : photo.jpeg, newEmail: needsEmail ? email.schedTrimmed : nil, l10n: l10n
                )
            }
        }
    }

    @ViewBuilder private func options(backwards: Bool) -> some View {
        AdminText(text: l10n.t("invite-more-note"), style: .body)
        VStack(alignment: .leading, spacing: 0) {
            ForEach(inviteGrants(for: role), id: \.self) { grant in
                MbCheckbox(
                    label: AdminWords.permission(grant, l10n),
                    isOn: Binding(get: { grants.contains(grant) }, set: { if $0 { grants.insert(grant) } else { grants.remove(grant) } })
                )
            }
        }
        if role != "guardian" { MbProfilePhotoPicker(draft: photo) }
        date(l10n.t("android-invite-start-date"), $startsOn, error: nil)
        date(l10n.t("membership-end-date-label"), $endsOn, error: backwards ? l10n.t("android-absence-error-order") : nil)
    }

    private func date(_ label: String, _ value: Binding<LocalDate?>, error: String?) -> some View {
        MbDatePicker(
            label: label, value: value.wrappedValue, weekendDays: setting.weekendDays,
            monthStyle: MonthStyle(setting: setting.monthNames), showHijri: setting.showHijri, error: error
        ) { value.wrappedValue = $0 }
    }
}
