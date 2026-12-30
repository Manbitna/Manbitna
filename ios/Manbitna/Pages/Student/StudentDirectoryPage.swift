import Observation
import SwiftUI
import Students002

/// The students list of the data view (046; port of Android `StudentDirectoryList`): the rows and the
/// group filter's choices.
@Observable @MainActor
final class StudentDirectoryModel {
    private(set) var groups: [MbOption] = []
    @ObservationIgnored private(set) var data: MbDataList<StudentSchemas.StudentSummary>!

    private let service: StudentsService

    /// `start` is what the page that opened the list asked for: a view, an import (FR-029, FR-031).
    init(service: StudentsService, start: [String: String] = [:]) {
        self.service = service
        data = MbDataList { [weak self] query, cursor in
            // Without `view` the API keeps its old default, applicants included, which no tab says.
            let page = try await service.listDirectory(query.merging(["view": "enrolled"]) { asked, _ in asked }, cursor: cursor)
            if let choices = page.groupChoices { self?.groups = choices.map { MbOption(id: $0.id, label: $0.label) } }
            return MbDataPage(
                items: page.items, nextCursor: page.nextCursor,
                views: (page.views ?? []).map { ($0.key, $0.count) }, total: page.total ?? page.items.count
            )
        }
        // 005 FR-037: a notice's review leads to the pupils with an unverified guardian.
        data.state.view = start["view"] ?? (start["attention"] == nil ? nil : "attention")
        data.state.filters = start.filter { $0.key == "import" || $0.key == "attention" }
    }

    /// The pupils of the selection. The bulk add takes ids, so «every result» is read page by page; a page that
    /// cannot be read stops it, never a part of the selection in silence.
    func selectedIds() async throws -> [String] {
        guard data.state.all else { return Array(data.state.ids) }
        let query = data.state.queryItems.merging(["view": "enrolled"]) { asked, _ in asked }
        var ids: [String] = []
        var cursor: String?
        repeat {
            let page = try await service.listDirectory(query, cursor: cursor, limit: 100)
            ids += page.items.map(\.studentId)
            cursor = page.nextCursor
        } while cursor != nil
        return ids
    }
}

/// The most cards one selection prints on a phone: one batch of the server.
private let cardBatch = 30

private struct StudentGrouping: Sendable { let count: Int }
private struct StudentAnswer: Sendable { let student: StudentSchemas.StudentDetail; let target: StudentSchemas.StudentStatus }

/// Student directory (002 T065; US2, FR-009, FR-010), on the one data view (046).
struct StudentDirectoryPage: View {
    let page: StudentPageContext

    @State private var model: StudentDirectoryModel
    @State private var printing = DirectoryPrintModel()
    @State private var callTarget: StudentSchemas.GuardianLinkView?
    @State private var called: StudentSchemas.StudentDetail?
    @State private var noPhone = false
    @State private var grouping: StudentGrouping?
    @State private var answering: StudentAnswer?
    @Environment(\.inviter) private var inviter
    @Environment(\.schoolDigits) private var digits
    @Environment(\.l10n) private var l10n
    @Environment(\.insuranceMarker) private var marker
    @Environment(\.mbTheme) private var theme

    init(page: StudentPageContext) {
        self.page = page
        _model = State(initialValue: StudentDirectoryModel(service: page.service, start: page.route.prefill))
    }

    private var data: MbDataList<StudentSchemas.StudentSummary> { model.data }
    private var office: Bool { page.access.office }
    private var title: String { l10n.t("students-directory-title") }

    var body: some View {
        MbDataListView(
            list: data, rows: data.page.items.map(row), emptyText: emptyText, views: views,
            searchLabel: l10n.t(page.access.contacts ? "students-directory-search-label-contact" : "students-directory-search-label"),
            filters: filters, onOpen: { page.open(.StudentRecord, id: $0.id) }, bulk: bulk, fields: fields, choiceList: "students",
            onFailure: { page.report(StudentFailure($0)) }, title: title,
            document: { [service = page.service] state throws(APIError) in try await service.printSelection(state, cards: false) }
        )
        .background(theme.colors.bg)
        .onChange(of: printing.failure) { _, failure in if let failure { page.report(StudentFailure(failure)) } }
        .quickLookPreview($printing.document)
        .studentSheet($callTarget, title: { _ in l10n.t("call-sheet-title") }) { link in
            if let called, let contact = link.contact, let e164 = contact.phoneE164 {
                StudentCallSheet(
                    page: page, studentId: called.studentId, guardianId: link.guardianId, guardianName: link.displayName,
                    relationshipLabel: StudentLabels.relationship(link.relationship, sex: called.sex, l10n),
                    phoneE164: e164, phoneDisplay: contact.phoneDisplay ?? e164, phoneVerified: contact.phoneVerified,
                    onClose: { callTarget = nil }
                )
            }
        }
        .studentSheet($grouping, title: { _ in l10n.t("students-add-to-group") }) { chosen in
            AddToGroupSheet(
                service: page.groups, who: digits.format(l10n.t("students-selected-count", chosen.count)), count: chosen.count,
                today: StudentFormat(app: page.app, l10n: l10n, digits: digits).todayISO, studentIds: { try await model.selectedIds() }
            ) { placed, label in
                grouping = nil
                inviter?.toast.show(digits.format(placed.message(label, l10n)))
                data.state = data.state.leaveSelection()
                Task { await data.load() }
            }
        }
        // 002 FR-029: an applicant is answered from the list, in one sheet.
        .studentSheet($answering, title: { answer in
            let words = StudentStatusWording.keys(from: answer.student.status, to: answer.target, female: answer.student.sex == .female)
            return l10n.t(words.title, answer.student.sex == .female ? "female" : "male", answer.student.displayName)
        }) { answer in
            StudentStatusSheet(page: page, student: answer.student, target: answer.target) { _ in
                answering = nil
                Task { await data.load() }
            }
        }
        .onChange(of: inviter?.revision) { Task { await data.load() } }
        .alert(l10n.t("attention-no-phone"), isPresented: $noPhone) { Button(l10n.t("action-close")) {} }
        .toolbar {
            if office {
                ToolbarItemGroup(placement: .topBarTrailing) {
                    MbIconButton(icon: "plus", label: l10n.t("students-new-title")) { page.open(.Enrol) }
                    Menu {
                        Button(l10n.t("import-action")) { page.open(.Import) }
                        Button(l10n.t("duplicates-title")) { page.open(.Duplicates) }
                    } label: {
                        MbIconImage(name: "ellipsis", size: Tokens.Size.iconLg, color: theme.colors.fg)
                            .frame(width: Tokens.Size.touchTarget, height: Tokens.Size.touchTarget)
                    }
                    .accessibilityLabel(Text(verbatim: l10n.t("nav-more")))
                }
            }
        }
    }

    // Follow-up always shows what is missing, so there is nothing to choose there (FR-009).
    private var fields: [MbColumn] {
        guard data.state.view != "attention" else { return [] }
        var out = [
            MbColumn(key: "name", label: l10n.t("ui-col-name"), kind: .fixed),
            MbColumn(key: "group", label: l10n.t("students-col-group")),
            MbColumn(key: "guardian", label: l10n.t("students-col-guardian")),
            MbColumn(key: "number", label: l10n.t("ui-col-id"), kind: .additional),
        ]
        if mayInvite { out.append(MbColumn(key: "account", label: l10n.t("invite-account-column"), kind: .additional)) }
        if office { out.append(MbColumn(key: "insurance", label: l10n.t("insurance-col"), kind: .additional)) }
        out.append(MbColumn(key: "status", label: l10n.t("ui-col-status"), kind: .fixed))
        return out
    }

    /// The server sends the accounts only to someone who may invite.
    private var mayInvite: Bool { inviter != nil && data.page.items.contains { $0.guardiansAccount != nil } }

    private func accountState(_ account: StudentSchemas.StudentSummary.GuardiansAccountPayload) -> String {
        switch account.state {
        case "none": l10n.t("invite-state-none")
        case "no_email": l10n.t("invite-state-no-email")
        case "sent": l10n.t("invite-state-sent")
        default: l10n.t("invite-state-account")
        }
    }

    private var views: [MbViewTab] {
        data.page.views.map { view in
            let key = switch view.key {
            case "attention": "students-stat-attention"
            case "applicant": "students-stat-applicants"
            case "archived": "students-view-archived"
            default: "students-stat-enrolled"
            }
            return MbViewTab(key: view.key, label: l10n.t(key), count: view.count)
        }
    }

    private var filters: [MbDataFilter] {
        var out: [MbDataFilter] = []
        let none = office ? [MbOption(id: "none", label: l10n.t("students-filter-no-group"))] : []
        if office || !model.groups.isEmpty {
            out.append(MbDataFilter(name: "group", label: l10n.t("students-col-group"), choices: none + model.groups))
        }
        // Offered only while it is on: a page of an import opened the list with it (FR-031).
        if let id = data.state.filters["import"] {
            out.append(MbDataFilter(name: "import", label: l10n.t("students-filter-import"), choices: [MbOption(id: id, label: l10n.t("import-view-created"))]))
        }
        if office {
            out.append(l10n.insuranceFilter)
            out.append(MbDataFilter(name: "guardian", label: l10n.t("students-col-guardian"), choices: [
                MbOption(id: "none", label: l10n.t("students-filter-guardian-none")),
                MbOption(id: "unverified", label: l10n.t("students-filter-guardian-unverified")),
            ]))
            out.append(MbDataFilter(
                name: "attention", label: l10n.t("students-filter-attention-label"),
                choices: StudentSchemas.Attention.allCases.map { MbOption(id: $0.rawValue, label: StudentLabels.attention($0, l10n)) }
            ))
        }
        return out
    }

    private var emptyText: String {
        if data.state.view != nil { return l10n.t("students-empty-filter") }
        return l10n.t(office ? "students-empty-office" : "students-empty-teacher")
    }

    private var bulk: [MbDataAction] {
        let selected = data.state.selectedCount(total: data.page.total)
        guard office else { return [] }
        // Always in the bar: a button that came with the first tick would push the rows down under the next tap.
        let state = data.state
        let group = MbDataAction(label: l10n.t("students-add-to-group"), icon: "users") { grouping = StudentGrouping(count: selected) }
        let invite = MbDataAction(label: l10n.t("invite-guardians-action"), icon: "mail") {
            inviter?.inviteMany { .students(state.all ? try await model.selectedIds() : Array(state.ids)) }
        }
        return [group] + (mayInvite ? [invite] : []) + l10n.insuranceBulk { mark(state, $0) } + [MbDataAction(label: l10n.t("attendance-cards-print"), icon: "id-card", enabled: selected <= cardBatch) {
            Task { [service = page.service] in
                await printing.run(
                    ListPrint { () async throws(APIError) -> Data in try await service.printSelection(state, cards: true) },
                    title: title
                )
            }
        }]
    }

    private func mark(_ state: MbDataViewState, _ insured: Bool) {
        Task {
            do throws(APIError) {
                try await marker.mark(.students, state, insured)
                await data.load()
            } catch {
                page.report(StudentFailure(error))
            }
        }
    }

    private func row(_ item: StudentSchemas.StudentSummary) -> MbDataRow {
        let attention = data.state.view == "attention"
        var parts: [String] = []
        parts += attention ? (item.attention ?? []).map { StudentLabels.attention($0, l10n) } : []
        parts += item.groups?.compactMap { $0.value as? String } ?? []
        if item.matchedVia == .guardianName, let via = item.viaGuardian {
            parts.append(l10n.t("students-via-name", relationshipWord(via.relationship), via.name))
        } else if item.matchedVia == .guardianPhone, let via = item.viaGuardian {
            parts.append(l10n.t("students-via-phone", relationshipWord(via.relationship), via.name))
        } else if let guardian = item.primaryGuardian {
            parts.append(l10n.t("students-row-guardian", relationshipWord(guardian.relationship), guardian.name))
        }
        var menu: [MbDataAction] = []
        // 057 FR-023: the row says where the pupil's guardians stand and invites whoever is missing.
        if let missing = item.guardiansAccount?.toInvite, !missing.isEmpty {
            menu.append(MbDataAction(label: l10n.t("invite-guardians-action"), icon: "mail") {
                inviter?.inviteGuardians(of: item.displayName, missing.compactMap { person in
                    InviteAccount(state: person.state).map { InviteTarget(personId: person.personId, name: person.name, account: $0, role: "guardian") }
                }, l10n)
            })
        }
        if page.access.contacts {
            menu.append(MbDataAction(label: l10n.t("students-action-call"), icon: "phone") { Task { await call(item.studentId) } })
        }
        if page.access.allows(.PresenceCompose) {
            menu.append(MbDataAction(label: l10n.t("students-action-presence"), icon: "bell") { page.open(.PresenceCompose, id: item.studentId) })
        }
        if office {
            menu.append(MbDataAction(label: l10n.t("action-edit"), icon: "pencil") { page.open(.EditStudent, id: item.studentId) })
        }
        if let insured = item.insured {
            menu.append(l10n.insuranceAction(insured) { mark(InsuranceMarker.one(item.studentId), $0) })
        }
        return MbDataRow(
            id: item.studentId, title: item.displayName,
            second: parts.isEmpty ? mbLtr(item.schoolNumber) : parts.joined(separator: " · "),
            // The view of the applicants says it for every row.
            chip: attention || data.state.view == "applicant" ? nil : MbDataChip(
                kind: item.status == .enrolled ? .present : .neutral, label: StudentLabels.status(item.status, l10n)
            ),
            menu: menu,
            answers: office && data.state.view == "applicant" ? [
                MbDataAction(label: l10n.t("students-accept"), icon: "check") { Task { await answer(item.studentId, .enrolled) } },
                MbDataAction(label: l10n.t("students-decline"), icon: "x", danger: true) { Task { await answer(item.studentId, .withdrawn) } },
            ] : [],
            details: [
                "group": (item.groups?.compactMap { $0.value as? String } ?? []).joined(separator: "، "),
                "guardian": item.primaryGuardian.map { l10n.t("students-row-guardian", relationshipWord($0.relationship), $0.name) } ?? "",
                "number": mbLtr(item.schoolNumber),
                "account": item.guardiansAccount.map(accountState) ?? "",
                "insurance": item.insured.map(l10n.insurance) ?? "",
            ]
        )
    }

    private func answer(_ studentId: String, _ target: StudentSchemas.StudentStatus) async {
        do {
            answering = StudentAnswer(student: try await page.service.getStudent(studentId), target: target)
        } catch {
            page.report(error)
        }
    }

    private func call(_ studentId: String) async {
        do {
            let detail = try await page.service.getStudent(studentId)
            called = detail
            callTarget = detail.guardians.first { $0.contact?.phoneE164 != nil }
            noPhone = callTarget == nil
        } catch {
            page.report(error)
        }
    }

    private func relationshipWord(_ relationship: StudentSchemas.Relationship?) -> String {
        relationship.map { StudentLabels.relationship($0, l10n) } ?? ""
    }
}
