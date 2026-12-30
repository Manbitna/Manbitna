import Observation
import SwiftUI

/// One guardian slot of the enrolment form (Android `GuardianDraft`).
struct StudentGuardianDraft: Hashable, Sendable {
    var existingGuardianId: String?
    var existingPersonId: String?
    var existingLabel: String?
    var nameAr = ""
    var nameLatin = ""
    var phone = ""
    var email = ""
    var sendInvitation = true
    var language = StudentSchemas.ContactLanguage.ar
    /// Nobody chose it yet: the form never guesses.
    var relationship: StudentSchemas.Relationship?
    var receivesAttendance = true
    var canSeeCharges = false
    var isPayer = false
    var verificationDocument: StudentSchemas.VerificationDocument?

    /// The link's settings without the person: who it is changes, not what was ticked for them.
    func keepingLink() -> StudentGuardianDraft {
        StudentGuardianDraft(
            relationship: relationship, receivesAttendance: receivesAttendance, canSeeCharges: canSeeCharges, isPayer: isPayer,
            verificationDocument: verificationDocument
        )
    }

    var isBlank: Bool {
        existingGuardianId == nil && existingPersonId == nil
            && [nameAr, nameLatin, phone, email].allSatisfy { $0.trimmingCharacters(in: .whitespaces).isEmpty }
    }
}

/// State holder of student enrolment (Android `EnrolStudentViewModel`; 002 T033, T045): search before add,
/// up to three guardian slots, the 409 advisory confirmation and resend, and 422 field errors.
@Observable @MainActor
final class EnrolStudentModel {
    static let maxGuardians = 3

    var searchQuery = ""
    private(set) var searchStudents: [StudentSchemas.StudentSummary] = []
    private(set) var searchCandidates: [StudentSchemas.GuardianCandidate] = []

    var nameAr = ""
    var nameLatin = ""
    var sex: StudentSchemas.Sex?
    var dateOfBirth = ""
    var schoolNumber = ""
    var adultLearner = false
    var status = StudentSchemas.StudentCreate.StatusPayload.enrolled
    var guardians = [StudentGuardianDraft()]
    var group = GroupPick()
    /// FR-025: who the school already has under the name typed in each guardian section.
    private(set) var guardianMatches: [Int: [StudentSchemas.GuardianCandidate]] = [:]
    private(set) var refusal = MbRefusal()

    let canEnterPhone: Bool
    let canInvite: Bool
    let submissionId = UUID().uuidString
    var nameMatches: [StudentSchemas.StudentSummary] = []
    private(set) var submitting = false
    private(set) var fieldErrors: [String: String] = [:]
    private(set) var failure: StudentFailure?
    private(set) var pendingConflict: StudentFailure?
    var confirmDistinct = false
    var confirmSharedPhone = false
    private(set) var created: StudentSchemas.StudentDetail?

    private let service: any EnrolmentService
    private var searchGeneration = 0

    init(service: any EnrolmentService, canEnterPhone: Bool, canInvite: Bool = false) {
        self.service = service
        self.canEnterPhone = canEnterPhone
        self.canInvite = canInvite
    }

    /// Anything the person can still change: when it changes, a pending advisory no longer applies.
    struct Signature: Hashable {
        var nameAr: String, nameLatin: String, sex: StudentSchemas.Sex?, dateOfBirth: String, schoolNumber: String
        var adultLearner: Bool, status: StudentSchemas.StudentCreate.StatusPayload, guardians: [StudentGuardianDraft]
    }

    var signature: Signature {
        Signature(
            nameAr: nameAr, nameLatin: nameLatin, sex: sex, dateOfBirth: dateOfBirth, schoolNumber: schoolNumber,
            adultLearner: adultLearner, status: status, guardians: guardians
        )
    }

    func formChanged() {
        if signature == linked { return }
        pendingConflict = nil
    }

    func updateSearch() async {
        searchGeneration += 1
        let mine = searchGeneration
        let text = searchQuery.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty else {
            searchStudents = []
            searchCandidates = []
            return
        }
        let students = (try? await service.listStudents(
            query: text, statuses: StudentSchemas.StudentStatus.allCases, attention: nil, cursor: nil, limit: 10
        ))?.items ?? []
        let people = (try? await service.guardianCandidates(query: text)) ?? []
        guard !Task.isCancelled, mine == searchGeneration, text == searchQuery.trimmingCharacters(in: .whitespacesAndNewlines) else { return }
        searchStudents = students
        searchCandidates = people
    }

    func searchName(_ query: String) async {
        let text = query.trimmingCharacters(in: .whitespacesAndNewlines)
        let matches = text.count < 2 ? [] : ((try? await service.listStudents(
            query: text, statuses: StudentSchemas.StudentStatus.allCases, attention: nil, cursor: nil, limit: 8
        ))?.items ?? [])
        guard !Task.isCancelled, query == nameAr else { return }
        nameMatches = matches
    }

    func addGuardianSlot() {
        guard guardians.count < Self.maxGuardians else { return }
        guardians.append(StudentGuardianDraft())
    }

    /// Looks up the Arabic name typed in a guardian section, so the same parent is not created twice (FR-025).
    func searchGuardian(_ index: Int, _ query: String) async {
        let text = query.trimmingCharacters(in: .whitespacesAndNewlines)
        let found = text.count < 2 ? [] : ((try? await service.guardianCandidates(query: text)) ?? [])
        guard !Task.isCancelled, guardians.indices.contains(index), guardians[index].existingLabel == nil, guardians[index].nameAr == query else { return }
        guardianMatches[index] = found
    }

    /// Puts an existing person in section `at`, or in the first empty one.
    func linkCandidate(_ candidate: StudentSchemas.GuardianCandidate, at index: Int? = nil) {
        guardianMatches = [:]
        var draft = index.map { guardians[$0].keepingLink() } ?? StudentGuardianDraft()
        draft.existingGuardianId = candidate.guardianId
        draft.existingPersonId = candidate.guardianId == nil ? candidate.personId : nil
        draft.existingLabel = candidate.displayName
        if let blank = index ?? guardians.firstIndex(where: \.isBlank) {
            guardians[blank] = draft
        } else if guardians.count < Self.maxGuardians {
            guardians.append(draft)
        }
        pendingConflict = nil
    }

    /// The drafts the last request carried: the school counts those, not the empty ones.
    private var sent: [Int] { guardians.indices.filter { !guardians[$0].isBlank } }

    private func draftIndex(of match: StudentSchemas.ConflictMatch) -> Int? {
        match.guardianIndex.flatMap { sent.indices.contains($0) ? sent[$0] : nil }
    }

    /// The relationship typed for the person a match is about: the words of the button agree with it.
    func relationship(of match: StudentSchemas.ConflictMatch) -> StudentSchemas.Relationship? {
        draftIndex(of: match).flatMap { guardians[$0].relationship }
    }

    /// «هي نفس الشخص»: the draft becomes that guardian and what was typed about a new person goes, then the form is
    /// sent again.
    func linkMatch(_ match: StudentSchemas.ConflictMatch, photo: String? = nil) async {
        guard let guardian = match.guardian, var conflict = pendingConflict, let index = draftIndex(of: match) else { return }
        var draft = guardians[index].keepingLink()
        draft.existingGuardianId = guardian.guardianId
        draft.existingLabel = guardian.displayName
        conflict.matches.removeAll { $0.guardian != nil && $0.guardianIndex == match.guardianIndex }
        if !conflict.matches.contains(where: { $0.guardian != nil }) { conflict.needs.removeAll { $0 == "shared_phone" } }
        guardians[index] = draft
        pendingConflict = conflict
        linked = signature
        await submit(photo: photo)
    }

    /// The form as `linkMatch` left it: that change is an answer to the conflict, not an edit that withdraws it.
    @ObservationIgnored private var linked: Signature?

    private func nonEmpty(_ text: String) -> String? {
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        return trimmed.isEmpty ? nil : trimmed
    }

    /// Nil while a choice the school requires is missing: `missing` says which.
    func request(photo: String? = nil) -> StudentSchemas.StudentCreate? {
        guard let sex, missing.isEmpty else { return nil }
        let attaches: [StudentSchemas.GuardianAttach] = guardians.filter { !$0.isBlank }.enumerated().map { index, g in
            let link = StudentSchemas.LinkSettings(
                relationship: g.relationship ?? .other, priority: index + 1, receivesAttendance: g.receivesAttendance,
                canSeeCharges: g.canSeeCharges, isPayer: g.isPayer
            )
            if let existing = g.existingGuardianId {
                return .init(guardianId: existing, link: link, verificationDocument: g.verificationDocument)
            }
            return .init(
                sendInvitation: canInvite && g.existingPersonId == nil && nonEmpty(g.email) != nil && g.sendInvitation,
                newGuardian: .init(
                    nameAr: nonEmpty(g.nameAr), nameLatin: nonEmpty(g.nameLatin), personId: g.existingPersonId,
                    phone: canEnterPhone ? nonEmpty(studentAscii(g.phone)) : nil, email: nonEmpty(g.email),
                    contactLanguage: g.language
                ),
                link: link, verificationDocument: g.verificationDocument
            )
        }
        return .init(
            submissionId: submissionId,
            nameAr: nonEmpty(nameAr), nameLatin: nonEmpty(nameLatin), sex: sex, dateOfBirth: studentAscii(dateOfBirth),
            schoolNumber: nonEmpty(studentAscii(schoolNumber)), adultLearner: adultLearner, status: status,
            groupId: group.id, capacityOverrideReason: group.overrideReason,
            guardians: attaches, confirmations: confirmations(), photo: photo
        )
    }

    /// What is still empty and required, by field, as the school would say it.
    private var missing: [String: String] {
        var out: [String: String] = [:]
        if nonEmpty(nameAr) == nil && nonEmpty(nameLatin) == nil { out["name_ar"] = "validation_name_required" }
        if sex == nil { out["sex"] = "validation_required" }
        if dateOfBirth.isEmpty { out["date_of_birth"] = "validation_required" }
        for index in sent {
            let g = guardians[index]
            if g.existingLabel == nil && nonEmpty(g.nameAr) == nil && nonEmpty(g.nameLatin) == nil {
                out["guardians.\(index).name_ar"] = "validation_name_required"
            }
            if g.relationship == nil { out["guardians.\(index).relationship"] = "validation_required" }
        }
        return out
    }

    private static let studentFields = [
        "name_ar", "name_latin", "sex", "date_of_birth", "school_number", "status", "group_id", "capacity_override_reason",
    ]
    private static let guardianFields = ["name_ar", "name_latin", "phone", "email", "language", "relationship", "verification"]
    /// Where the form shows a conflict: not a field, but the box with what the school already has.
    static let conflictField = "conflict"

    private var places: [String] {
        Self.studentFields + guardians.indices.flatMap { index in Self.guardianFields.map { "guardians.\(index).\($0)" } }
    }

    /// Every refusal no field of the form shows, for the message beside the button.
    var elsewhere: [String] { fieldErrors.filter { !places.contains($0.key) }.map(\.value) }

    private func refuse(_ errors: [String: String]) {
        fieldErrors = errors
        let first = places.first { errors[$0] != nil } ?? (pendingConflict == nil ? nil : Self.conflictField)
        refusal = MbRefusal(field: first, attempt: refusal.attempt + 1)
    }

    /// `guardians.0.phone` of the request, at the place of that draft in the form.
    private func atDraft(_ key: String) -> String {
        let parts = key.split(separator: ".", maxSplits: 2).map(String.init)
        guard parts.count == 3, parts[0] == "guardians", let index = Int(parts[1]), sent.indices.contains(index) else { return key }
        return "guardians.\(sent[index]).\(parts[2])"
    }

    private func confirmations() -> StudentSchemas.Confirmations? {
        guard let conflict = pendingConflict else { return nil }
        let distinct: [String] = conflict.needs.contains("distinct_from") && confirmDistinct
            ? conflict.matches.compactMap { $0.student?.studentId } : []
        let shared: Bool? = conflict.needs.contains("shared_phone") && confirmSharedPhone ? true : nil
        guard !distinct.isEmpty || shared != nil else { return nil }
        return .init(distinctFrom: distinct.isEmpty ? nil : distinct, sharedPhone: shared)
    }

    /// One pupil, however often the button is pressed: a second press waits, and every try carries `submissionId`.
    func submit(photo: String? = nil) async {
        guard !submitting, created == nil else { return }
        failure = nil
        guard let body = request(photo: photo) else { return refuse(missing) }
        submitting = true
        fieldErrors = [:]
        failure = nil
        defer { submitting = false }
        do {
            created = try await service.createStudent(body)
            pendingConflict = nil
            confirmDistinct = false
            confirmSharedPhone = false
        } catch {
            failure = error
            if error.code == "capacity_exceeded", error.problem?.canOverride == true {
                refuse(["capacity_override_reason": error.problem?.title ?? ""])
            } else if error.problem?.status == 409, !error.needs.isEmpty {
                pendingConflict = error
                confirmDistinct = false
                confirmSharedPhone = false
                refuse([:])
            } else {
                refuse(Dictionary(error.fieldErrors.map { (atDraft($0.key), $0.value) }) { first, _ in first })
            }
        }
    }
}

/// Student enrolment (Android `EnrolStudentScreen`; 002 T045; US1, FR-001..FR-008): search before add,
/// the student's details, 1 to 3 guardian sections (existing or new), link flags, optional desk
/// verification (the kind of document only, never its number) and the advisory confirmation.
struct EnrolStudentPage: View {
    let page: StudentPageContext

    @State private var model: EnrolStudentModel
    @State private var photo = ProfilePhotoDraft()
    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme
    @Environment(\.schoolDigits) private var digits

    init(page: StudentPageContext) {
        self.page = page
        _model = State(initialValue: EnrolStudentModel(service: page.service, canEnterPhone: page.access.contacts, canInvite: page.access.canInvite))
    }

    var body: some View {
        MbReveals(refusal: model.refusal) { ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s4) {
                if let created = model.created, let status = created.value2.invitationStatus?.rawValue {
                    MbBanner(kind: .info, text: l10n.t(invitationNotice(status)))
                    MbButton(l10n.t("action-continue")) { openCreated(created.studentId) }
                } else {
                    studentSection
                    MbProfilePhotoPicker(draft: photo)

                    VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                        StudentSectionTitle(text: l10n.t("students-search-people"))
                        MbSearchField(
                            label: l10n.t("students-search-label"), query: $model.searchQuery, clearLabel: l10n.t("action-close")
                        )
                        ForEach(model.searchStudents, id: \.studentId) { student in
                            MbListRow(
                                primary: student.displayName, secondary: studentIsolate(student.schoolNumber),
                                onTap: { page.open(.StudentRecord, id: student.studentId) }
                            )
                        }
                        ForEach(model.searchCandidates, id: \.personId) { person in
                            MbListRow(
                                primary: person.displayName, secondary: person.guardianId == nil ? l10n.t("guardians-use-for-student")
                                    : childrenLine(person.childrenNames ?? [], person.childrenCount ?? 0, l10n, digits),
                                onTap: { model.linkCandidate(person) }
                            )
                        }
                    }

                    guardianSections
                    conflictSection

                    // What no field above shows, beside the button that was pressed.
                    if let failure = model.failure, model.pendingConflict == nil {
                        MbBanner(kind: .error, text: ([failure.message(l10n)] + model.elsewhere).joined(separator: " "))
                    }
                    MbButton(l10n.t("students-submit-enrol"), size: .wide, loading: model.submitting, enabled: !photo.loading) {
                        Task { await model.submit(photo: photo.jpeg) }
                    }
                }
            }
            .padding(Tokens.Space.s4)
        } }
        .background(theme.colors.bg)
        // A form: its searches follow the typing, never a reappearance or a pull (028 FR-036, FR-037).
        .mbLoad(id: model.searchQuery, name: "search", refreshable: false) { () async -> Void in
            try? await Task.sleep(for: .milliseconds(300))
            guard !Task.isCancelled else { return }
            await model.updateSearch()
        }
        .mbLoad(id: model.nameAr, name: "name", refreshable: false) { () async -> Void in
            let query = model.nameAr
            model.nameMatches = []
            try? await Task.sleep(for: .milliseconds(300))
            guard !Task.isCancelled else { return }
            await model.searchName(query)
        }
        .onChange(of: model.signature) { _, _ in model.formChanged() }
        .onChange(of: model.created) { _, created in
            // The record replaces the form in the back stack.
            if let created, created.value2.invitationStatus == nil {
                openCreated(created.studentId)
            }
        }
        .onChange(of: model.failure) { _, failure in
            if let failure { page.report(failure) }
        }
    }

    private func openCreated(_ studentId: String) {
        page.back()
        page.open(.StudentRecord, id: studentId)
    }

    private func invitationNotice(_ status: String) -> String {
        switch status {
        case "submitted": "students-invite-submitted"
        case "held": "students-invite-held"
        case "replayed": "students-invite-replayed"
        default: "students-invite-unconfirmed"
        }
    }

    private var studentSection: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            StudentSectionTitle(text: l10n.t("students-section-student"))
            MbTextField(label: l10n.t("field-name-ar"), text: $model.nameAr, error: error("name_ar"))
                .mbField("name_ar", model.refusal)
            ForEach(model.nameMatches, id: \.studentId) { student in
                MbListRow(primary: student.displayName, secondary: studentIsolate(student.schoolNumber),
                          onTap: { page.open(.StudentRecord, id: student.studentId) })
            }
            MbTextField(label: l10n.t("field-name-latin"), text: $model.nameLatin, kind: .ltr, error: error("name_latin"))
                .mbField("name_latin", model.refusal)
            MbRadioGroup(
                legend: l10n.t("students-field-sex"),
                options: StudentSchemas.Sex.allCases.map { MbOption(id: $0.rawValue, label: StudentLabels.sex($0, l10n)) },
                selectedId: model.sex?.rawValue, error: error("sex"), required: true
            ) { if let value = StudentSchemas.Sex(rawValue: $0) { model.sex = value } }
            .mbField("sex", model.refusal)
            MbDateField(
                label: l10n.t("students-field-dob"), iso: $model.dateOfBirth,
                help: l10n.t("students-validation-dob"), error: error("date_of_birth"), required: true
            )
            .mbField("date_of_birth", model.refusal)
            MbTextField(
                label: l10n.t("students-field-school-number"), text: $model.schoolNumber, kind: .ltr,
                help: l10n.t("students-school-number-help"), error: error("school_number")
            )
            .mbField("school_number", model.refusal)
            MbSwitch(label: l10n.t("students-field-adult"), isOn: $model.adultLearner)
            MbRadioGroup(
                legend: l10n.t("students-field-status"),
                options: [StudentSchemas.StudentStatus.enrolled, .applicant].map {
                    MbOption(id: $0.rawValue, label: StudentLabels.status($0, sex: model.sex, l10n))
                },
                selectedId: model.status.rawValue, error: error("status")
            ) { if let value = StudentSchemas.StudentCreate.StatusPayload(rawValue: $0) { model.status = value } }
            .mbField("status", model.refusal)
            GroupField(service: page.groups, pick: $model.group, errors: model.fieldErrors)
                .mbField("group_id", model.refusal.field == "capacity_override_reason"
                    ? MbRefusal(field: "group_id", attempt: model.refusal.attempt) : model.refusal)
                .id("capacity_override_reason")
        }
    }

    private func error(_ key: String) -> String? { studentFieldError(model.fieldErrors[key], l10n) }

    private var guardianSections: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s4) {
            StudentSectionTitle(text: l10n.t("students-section-guardians"))
            ForEach(model.guardians.indices, id: \.self) { index in
                StudentGuardianDraftSection(
                    index: index, draft: $model.guardians[index], canEnterPhone: model.canEnterPhone, canInvite: model.canInvite,
                    fieldErrors: model.fieldErrors, refusal: model.refusal, matches: model.guardianMatches[index] ?? [],
                    onSearch: { await model.searchGuardian(index, $0) }, onLink: { model.linkCandidate($0, at: index) }
                )
            }
            if model.guardians.count < EnrolStudentModel.maxGuardians {
                MbButton(l10n.t("guardians-add-action"), variant: .secondary) { model.addGuardianSlot() }
            }
        }
    }

    @ViewBuilder private var conflictSection: some View {
        if let conflict = model.pendingConflict {
            VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                MbBanner(kind: .warning, text: conflict.message(l10n))
                if conflict.needs.contains("distinct_from") {
                    ForEach(conflict.matches.compactMap(\.student), id: \.studentId) { match in
                        MbListRow(primary: match.displayName, secondary: studentIsolate(match.schoolNumber))
                    }
                    MbCheckbox(label: l10n.t("students-confirm-distinct"), isOn: $model.confirmDistinct)
                }
                if conflict.needs.contains("shared_phone") {
                    ForEach(Array(conflict.matches.enumerated().filter { $1.guardian != nil }), id: \.offset) { _, match in
                        GuardianMatchRow(match: match, relationship: model.relationship(of: match), loading: model.submitting) {
                            Task { await model.linkMatch(match, photo: photo.jpeg) }
                        }
                    }
                    MbCheckbox(label: l10n.t("students-confirm-phone"), isOn: $model.confirmSharedPhone)
                }
            }
            .mbField(EnrolStudentModel.conflictField, model.refusal)
        }
    }
}

/// One guardian section of the enrolment form (Android `GuardianDraftSection`).
struct StudentGuardianDraftSection: View {
    let index: Int
    @Binding var draft: StudentGuardianDraft
    let canEnterPhone: Bool
    let canInvite: Bool
    let fieldErrors: [String: String]
    let refusal: MbRefusal
    /// Who the school already has under the typed name (FR-025).
    let matches: [StudentSchemas.GuardianCandidate]
    let onSearch: (String) async -> Void
    let onLink: (StudentSchemas.GuardianCandidate) -> Void

    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    private func error(_ field: String) -> String? { studentFieldError(fieldErrors[key(field)], l10n) }
    private func key(_ field: String) -> String { "guardians.\(index).\(field)" }

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            StudentSectionTitle(text: l10n.t("guardians-section-n", digits.format(index + 1)))
            if let label = draft.existingLabel {
                MbBanner(
                    kind: .info,
                    text: l10n.t(draft.existingGuardianId != nil ? "guardians-existing-note" : "guardians-person-note", label)
                )
            } else {
                MbTextField(label: l10n.t("field-name-ar"), text: $draft.nameAr, error: error("name_ar"))
                    .mbField(key("name_ar"), refusal)
                    .task(id: draft.nameAr) {
                        let query = draft.nameAr
                        try? await Task.sleep(for: .milliseconds(300))
                        guard !Task.isCancelled else { return }
                        await onSearch(query)
                    }
                if !matches.isEmpty { MbFieldMessage(text: l10n.t("guardians-in-school")) }
                ForEach(matches, id: \.personId) { candidate in GuardianCandidateRow(candidate: candidate) { onLink(candidate) } }
                MbTextField(label: l10n.t("field-name-latin"), text: $draft.nameLatin, kind: .ltr)
                if canEnterPhone {
                    MbTextField(
                        label: l10n.t("guardians-field-phone"), text: $draft.phone, kind: .ltr,
                        help: l10n.t("guardians-phone-help"), error: error("phone")
                    )
                    .mbField(key("phone"), refusal)
                }
                MbTextField(
                    label: l10n.t("guardians-field-email"), text: $draft.email, kind: .ltr,
                    error: error("email")
                )
                .mbField(key("email"), refusal)
                if canInvite && !draft.email.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                    MbCheckbox(label: l10n.t("creation-invite-guardian"), isOn: $draft.sendInvitation)
                }
                MbSelect(
                    label: l10n.t("guardians-field-language"),
                    options: StudentSchemas.ContactLanguage.allCases.map { MbOption(id: $0.rawValue, label: StudentLabels.language($0, l10n)) },
                    selectedId: draft.language.rawValue
                ) { if let value = StudentSchemas.ContactLanguage(rawValue: $0) { draft.language = value } }
            }
            StudentLinkSettingsFields(
                relationship: $draft.relationship, receivesAttendance: $draft.receivesAttendance,
                canSeeCharges: $draft.canSeeCharges, isPayer: $draft.isPayer, document: $draft.verificationDocument,
                relationshipError: error("relationship"), documentError: error("verification")
            )
            .mbField(key("relationship"), refusal)
        }
    }
}

/// Relationship, the three link flags and the desk verification document: the end of a guardian form.
struct StudentLinkSettingsFields: View {
    @Binding var relationship: StudentSchemas.Relationship?
    @Binding var receivesAttendance: Bool
    @Binding var canSeeCharges: Bool
    @Binding var isPayer: Bool
    @Binding var document: StudentSchemas.VerificationDocument?
    var relationshipError: String?
    var documentError: String?

    @Environment(\.l10n) private var l10n

    var body: some View {
        MbSelect(
            label: l10n.t("guardians-field-relationship"),
            options: StudentLabels.assignable.map { MbOption(id: $0.rawValue, label: StudentLabels.relationship($0, l10n)) },
            selectedId: relationship?.rawValue, error: relationshipError
        ) { if let value = StudentSchemas.Relationship(rawValue: $0) { relationship = value } }
        MbCheckbox(label: l10n.t("guardians-flag-attendance"), isOn: $receivesAttendance)
        MbCheckbox(label: l10n.t("guardians-flag-charges"), isOn: $canSeeCharges)
        MbCheckbox(label: l10n.t("guardians-flag-payer"), isOn: Binding(get: { isPayer }, set: { on in
            isPayer = on
            // Who pays sees what there is to pay; the office can still untick it.
            if on { canSeeCharges = true }
        }))
        MbSelect(
            label: l10n.t("guardians-verify-document"),
            options: [MbOption(id: "", label: l10n.t("status-none"))]
                + StudentSchemas.VerificationDocument.allCases.map { MbOption(id: $0.rawValue, label: StudentLabels.document($0, l10n)) },
            selectedId: document?.rawValue ?? "", error: documentError
        ) { document = StudentSchemas.VerificationDocument(rawValue: $0) }
    }
}
