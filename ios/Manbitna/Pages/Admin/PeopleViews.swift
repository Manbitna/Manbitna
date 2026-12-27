import SwiftUI
import Conversations031

// People and role management (feature 017 T061; parity P16; 001 US3, US5; 013 one people directory). Port of
// Android `admin/people/PeopleScreen.kt` and the membership part of `admin/memberships/`.

/// P16 PeopleAdmin: the people of the school with their roles, invitations and the actions on them.
struct PeopleAdminView: View {
    @State private var writable: [String: (person: String, audience: ConvRecipient.AsPayload)] = [:]
    @Environment(\.writer) private var writer
    let kit: AdminKit
    @State private var model: PeopleModel
    @State private var creating = false
    @State private var emailTarget: Admin.Person?
    @State private var inviteTarget: Admin.Person?
    @State private var revokeTarget: Admin.Invitation?
    @State private var revoking = false
    @State private var reason = ""

    @Environment(\.l10n) private var l10n
    @Environment(\.insuranceMarker) private var marker
    @Environment(\.mbTheme) private var theme

    init(kit: AdminKit) {
        self.kit = kit
        _model = State(initialValue: PeopleModel(service: kit.service))
    }

    var body: some View {
        VStack(spacing: 0) {
            VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                MbButton(l10n.t("people-add")) { creating = true }
                NoticeBanner(text: AdminWords.peopleNotice(model.notice, l10n), onClose: model.clearNotice)
                AdminFailure(failure: model.failure, onClose: { model.failure = nil })
                if !model.recentInvitations.isEmpty { invitations }
            }
            .padding(.horizontal, Tokens.Space.s4)
            MbDataListView(
                list: model.data, rows: model.data.page.items.map(row), emptyText: l10n.t("people-empty"), views: views,
                searchLabel: l10n.t("people-search-label"), filters: filters,
                onOpen: { row in emailTarget = model.data.page.items.first { $0.id == row.id } },
                bulk: l10n.insuranceBulk { mark(model.data.state, $0) },
                onFailure: { if let failure = $0 as? APIError { model.failure = failure } },
                title: l10n.t("people-title"),
                document: { [service = kit.service] state throws(APIError) in try await service.printPeople(state) }
            )
            .task(id: model.data.page.items.map(\.id)) {
                let ids = model.data.page.items.map(\.id)
                var found: [String: (person: String, audience: ConvRecipient.AsPayload)] = [:]
                for audience in [ConvRecipient.AsPayload.guardian, .staff] {
                    for (id, person) in await writer?.people(ids, audience) ?? [:] { found[id] = (person, audience) }
                }
                writable = found
            }
        }
        .background(theme.colors.bg)
        .mbBottomSheet(isPresented: $creating, title: l10n.t("person-form-title")) {
            CreatePersonSheet(model: model) { creating = false }
        }
        .mbBottomSheet(isPresented: sheet($emailTarget), title: l10n.t("field-email")) {
            if let person = emailTarget { EditEmailSheet(model: model, person: person) { emailTarget = nil } }
        }
        .mbBottomSheet(isPresented: sheet($inviteTarget)) {
            if let person = inviteTarget { InviteSheet(model: model, person: person, setting: kit.setting) { inviteTarget = nil } }
        }
        .mbDialog(
            isPresented: $revoking, title: l10n.t("invite-revoke"),
            message: revokeTarget.map { "\($0.email) · \(AdminWords.role($0.role, l10n))" } ?? "",
            confirmLabel: l10n.t("action-confirm"), destructive: true, reasonRequired: true, reason: $reason
        ) {
            if let invitation = revokeTarget { Task { await model.revokeInvitation(id: invitation.id, reason: reason) } }
        }
    }

    /// A binding that is on while a record is chosen and chooses nothing when it is closed.
    private func sheet<Value>(_ target: Binding<Value?>) -> Binding<Bool> {
        Binding(get: { target.wrappedValue != nil }, set: { if !$0 { target.wrappedValue = nil } })
    }

    // MARK: Recent invitations

    @ViewBuilder private var invitations: some View {
        AdminLabel(text: l10n.t("invitations-title"))
        ForEach(model.recentInvitations) { invitation in
            AdminCard {
                AdminText(text: "\(invitation.email) · \(AdminWords.role(invitation.role, l10n))")
                if let status = AdminWords.invitationStatus(invitation.status, l10n) {
                    AdminText(text: status, style: .small, muted: true)
                }
                if invitation.isOpen {
                    MbChipFlowLayout {
                        MbButton(l10n.t("invite-resend"), variant: .quiet) { Task { await model.resendInvitation(id: invitation.id) } }
                        MbButton(l10n.t("invite-revoke"), variant: .quiet) {
                            reason = ""
                            revokeTarget = invitation
                            revoking = true
                        }
                    }
                }
            }
        }
    }

    // MARK: The list

    private var views: [MbViewTab] {
        model.data.page.views.map { view in
            let key = switch view.key {
            case "without-email": "people-view-without-email"
            case "address-unset": "people-view-address-unset"
            case "invited": "people-view-invited"
            default: "people-view-all"
            }
            return MbViewTab(key: view.key, label: l10n.t(key), count: view.count)
        }
    }

    private func mark(_ state: MbDataViewState, _ insured: Bool) {
        Task {
            do throws(APIError) {
                try await marker.mark(.people, state, insured)
                await model.data.load()
            } catch {
                model.failure = error
            }
        }
    }

    private var filters: [MbDataFilter] {
        [
            l10n.insuranceFilter,
            MbDataFilter(
                name: "show", label: l10n.t("people-filter-label"),
                choices: ["guardians", "students", "all"].map { MbOption(id: $0, label: l10n.t("people-filter-\($0)")) },
                any: l10n.t("people-filter-staff")
            ),
            MbDataFilter(
                name: "role", label: l10n.t("invite-role-label"),
                choices: AdminChoices.roles.map { MbOption(id: $0, label: AdminWords.role($0, l10n)) }
            ),
        ]
    }

    private func row(_ person: Admin.Person) -> MbDataRow {
        var roles: [String] = []
        for role in person.memberships.map({ AdminWords.role($0.role, l10n) }) where !roles.contains(role) { roles.append(role) }
        // The office is told when the person has no email address, so no invitation can go out (US3).
        roles.append(person.hasEmail ? mbLTRIsolate(person.email ?? "") : l10n.t("person-email-needed-hint"))
        let current = person.memberships.first { $0.status == "active" }
            ?? person.memberships.first { $0.status == "invited" } ?? person.memberships.first
        var chip: MbDataChip?
        if let current, let label = AdminWords.membershipStatus(current.status, l10n) {
            let kind: MbStatusKind = current.status == "active" ? .present : current.status == "invited" ? .late : .neutral
            chip = MbDataChip(kind: kind, label: label)
        }
        var menu = [MbDataAction(label: l10n.t("field-email"), icon: "pencil") { emailTarget = person }]
        if person.hasEmail {
            menu.append(MbDataAction(label: l10n.t("invite-submit"), icon: "mail") { inviteTarget = person })
        }
        let open = person.memberships.filter(\.canManage)
        for membership in open {
            let title = l10n.t("membership-end-title")
            let label = open.count > 1 ? "\(title) · \(AdminWords.role(membership.role, l10n))" : title
            menu.append(MbDataAction(label: label, icon: "log-out", danger: true) {
                kit.context.open(SchoolRoute(.MembershipManage, id: person.id, relatedId: membership.id))
            })
        }
        if let insured = person.insured {
            roles.insert(l10n.insurance(insured), at: 0)
            menu.append(l10n.insuranceAction(insured) { mark(InsuranceMarker.one(person.id, filters: model.data.state.filters), $0) })
        }
        if let found = writable[person.id] {
            menu.append(MbDataAction(label: l10n.t("conversations-write"), icon: "message-circle") { writer?.write(found.person, found.audience) })
        }
        return MbDataRow(id: person.id, title: person.displayName, second: roles.joined(separator: " · "), chip: chip, menu: menu)
    }
}

// MARK: - Forms

/// A person's names and email: at least one name is needed, the school checks the rest.
private struct CreatePersonSheet: View {
    let model: PeopleModel
    let onDone: () -> Void

    @State private var nameAr = ""
    @State private var nameLatin = ""
    @State private var email = ""
    @Environment(\.l10n) private var l10n

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            MbTextField(label: l10n.t("field-name-ar"), text: $nameAr)
            MbTextField(label: l10n.t("field-name-latin"), text: $nameLatin)
            MbTextField(label: l10n.t("field-email"), text: $email, kind: .ltr)
            AdminFailure(failure: model.failure, onClose: { model.failure = nil })
            MbButton(
                l10n.t("action-save"), loading: model.loading,
                enabled: nameAr.adminNilIfBlank != nil || nameLatin.adminNilIfBlank != nil
            ) {
                Task { if await model.createPerson(nameAr: nameAr, nameLatin: nameLatin, email: email) { onDone() } }
            }
            MbButton(l10n.t("action-cancel"), variant: .secondary, action: onDone)
        }
        .padding(Tokens.Space.s4)
    }
}

/// Adds, corrects or (left empty) removes a person's email address.
private struct EditEmailSheet: View {
    let model: PeopleModel
    let person: Admin.Person
    let onDone: () -> Void

    @State private var email: String
    @Environment(\.l10n) private var l10n

    init(model: PeopleModel, person: Admin.Person, onDone: @escaping () -> Void) {
        self.model = model
        self.person = person
        self.onDone = onDone
        _email = State(initialValue: person.email ?? "")
    }

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            AdminText(text: person.displayName, style: .title)
            MbTextField(label: l10n.t("field-email"), text: $email, kind: .ltr, error: model.fieldErrors["email"])
            AdminFailure(failure: model.failure, showFields: false, onClose: { model.failure = nil })
            MbButton(l10n.t("action-save"), loading: model.loading) {
                Task { if await model.updateEmail(personId: person.id, email: email) { onDone() } }
            }
            MbButton(l10n.t("action-cancel"), variant: .secondary, action: onDone)
        }
        .padding(Tokens.Space.s4)
    }
}

/// An invitation: a role, the permissions it starts with and an optional first and last day.
private struct InviteSheet: View {
    let model: PeopleModel
    let person: Admin.Person
    let setting: AbsencePageSetting
    let onDone: () -> Void

    @State private var role = "teacher"
    @State private var photo = ProfilePhotoDraft()
    @State private var grants: Set<String> = []
    @State private var startsOn: LocalDate?
    @State private var endsOn: LocalDate?
    @Environment(\.l10n) private var l10n

    var body: some View {
        let backwards = adminEndsBeforeStart(start: startsOn, end: endsOn)
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            AdminText(text: "\(l10n.t("invite-form-title")) · \(person.displayName)", style: .title)
            MbSelect(
                label: l10n.t("invite-role-label"),
                options: AdminChoices.roles.map { MbOption(id: $0, label: AdminWords.role($0, l10n)) }, selectedId: role
            ) { role = $0 }
            if role != "guardian" { MbProfilePhotoPicker(draft: photo) }
            AdminLabel(text: l10n.t("invite-initial-grants-label"))
            VStack(alignment: .leading, spacing: 0) {
                ForEach(AdminChoices.invitationGrants, id: \.self) { grant in
                    MbCheckbox(
                        label: AdminWords.permission(grant, l10n),
                        isOn: Binding(
                            get: { grants.contains(grant) },
                            set: { if $0 { grants.insert(grant) } else { grants.remove(grant) } }
                        )
                    )
                }
            }
            // The dates are optional and chosen on a calendar in the school's language and digits, not typed.
            optionalDate(l10n.t("android-invite-start-date"), $startsOn, error: nil)
            optionalDate(l10n.t("membership-end-date-label"), $endsOn, error: backwards ? l10n.t("android-absence-error-order") : nil)
            AdminFailure(failure: model.failure, onClose: { model.failure = nil })
            MbButton(l10n.t("invite-submit"), loading: model.loading, enabled: !backwards && !photo.loading) {
                Task {
                    let chosen = AdminChoices.invitationGrants.filter(grants.contains)
                    if await model.invite(
                        personId: person.id, role: role, grants: chosen, startsOn: startsOn?.absenceISO,
                        endsOn: endsOn?.absenceISO, photo: role == "guardian" ? nil : photo.jpeg
                    ) { onDone() }
                }
            }
            MbButton(l10n.t("action-cancel"), variant: .secondary, action: onDone)
        }
        .padding(Tokens.Space.s4)
    }

    private func optionalDate(_ label: String, _ value: Binding<LocalDate?>, error: String?) -> some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s1) {
            MbDatePicker(
                label: label, value: value.wrappedValue, weekendDays: setting.weekendDays, monthStyle: MonthStyle(setting: setting.monthNames),
                showHijri: setting.showHijri, error: error
            ) { value.wrappedValue = $0 }
            if value.wrappedValue != nil {
                MbButton(l10n.t("android-date-clear"), variant: .quiet) { value.wrappedValue = nil }
            }
        }
    }
}

// MARK: - P16 MembershipManage

/// What a role's page needs: the person and the role the route names.
struct AdminMembershipTarget: Sendable {
    var person: Admin.Person
    var membership: Admin.Membership
}

/// Reads the person and role a route names, or says they are no longer there.
@MainActor
func loadMembershipTarget(kit: AdminKit, personId: String, membershipId: String) async throws(APIError) -> AdminMembershipTarget {
    let service = kit.service
    guard let found = try await MembershipManageModel.find(personId: personId, membershipId: membershipId, in: service) else {
        throw APIError.problem(APIProblem(status: 404, code: "not_found", title: "", errors: nil))
    }
    return AdminMembershipTarget(person: found.0, membership: found.1)
}

/// End a role with a date and a reason, and end all of the person's sessions (001 US5, FR-018, FR-019). The
/// school's refusal (for example the last manager) is its own sentence, shown beside the button that caused it.
struct MembershipManageView: View {
    let kit: AdminKit
    let target: AdminMembershipTarget
    @State private var model: MembershipManageModel
    @State private var endsOn: LocalDate?
    @State private var reason = ""
    @State private var endingSessions = false
    @State private var sessionReason = ""

    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme

    init(kit: AdminKit, target: AdminMembershipTarget) {
        self.kit = kit
        self.target = target
        _model = State(initialValue: MembershipManageModel(service: kit.service))
        _endsOn = State(initialValue: absenceToday(now: Date(), zone: kit.setting.zone))
    }

    var body: some View {
        SchedPage {
            SchedBody(text: AdminWords.role(target.membership.role, l10n))
            SchedBody(text: l10n.t("membership-end-warning"))
            AdminCard {
                AdminText(text: l10n.t("membership-end-title"), style: .title)
                VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                    MbDatePicker(
                        label: l10n.t("membership-end-date-label"), value: endsOn,
                        today: absenceToday(now: Date(), zone: kit.setting.zone), weekendDays: kit.setting.weekendDays,
                        monthStyle: MonthStyle(setting: kit.setting.monthNames), showHijri: kit.setting.showHijri
                    ) { endsOn = $0 }
                    MbTextArea(label: l10n.t("membership-end-reason-label"), text: $reason)
                    // The outcome sits right above the button that caused it.
                    AdminFailure(failure: model.endFailure, showFields: false)
                    MbButton(
                        l10n.t("membership-end-submit"), variant: .dangerFill, loading: model.loading,
                        enabled: endsOn != nil && reason.isAdminReason
                    ) {
                        guard let endsOn else { return }
                        Task { if await model.end(target: target.membership.id, endsOn: endsOn.absenceISO, reason: reason) { kit.context.back() } }
                    }
                }
            }
            AdminFailure(failure: model.sessionsFailure, showFields: false)
            if model.sessionsEnded {
                MbBanner(kind: .success, text: l10n.t("end-sessions-done"))
            }
            MbButton(l10n.t("end-sessions-action"), variant: .secondary, enabled: !model.loading) {
                sessionReason = ""
                endingSessions = true
            }
        }
        .mbPageTitle(target.person.displayName)
        .mbDialog(
            isPresented: $endingSessions, title: l10n.t("end-sessions-action"), message: target.person.displayName,
            confirmLabel: l10n.t("action-confirm"), destructive: true, reasonRequired: true, reason: $sessionReason
        ) {
            Task { await model.endSessions(target: target.membership.id, reason: sessionReason) }
        }
    }
}
