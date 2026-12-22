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
    var relationship = StudentSchemas.Relationship.mother
    var receivesAttendance = true
    var canSeeCharges = false
    var isPayer = false
    var verificationDocument: StudentSchemas.VerificationDocument?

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
    var sex = StudentSchemas.Sex.male
    var dateOfBirth = ""
    var schoolNumber = ""
    var adultLearner = false
    var status = StudentSchemas.StudentCreate.StatusPayload.enrolled
    var guardians = [StudentGuardianDraft(isPayer: true)]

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

    private let service: StudentsService
    private var searchGeneration = 0

    init(service: StudentsService, canEnterPhone: Bool, canInvite: Bool = false) {
        self.service = service
        self.canEnterPhone = canEnterPhone
        self.canInvite = canInvite
    }

    /// Anything the person can still change: when it changes, a pending advisory no longer applies.
    struct Signature: Hashable {
        var nameAr: String, nameLatin: String, sex: StudentSchemas.Sex, dateOfBirth: String, schoolNumber: String
        var adultLearner: Bool, status: StudentSchemas.StudentCreate.StatusPayload, guardians: [StudentGuardianDraft]
    }

    var signature: Signature {
        Signature(
            nameAr: nameAr, nameLatin: nameLatin, sex: sex, dateOfBirth: dateOfBirth, schoolNumber: schoolNumber,
            adultLearner: adultLearner, status: status, guardians: guardians
        )
    }

    func formChanged() {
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

    func linkCandidate(_ candidate: StudentSchemas.GuardianCandidate) {
        let draft = StudentGuardianDraft(
            existingGuardianId: candidate.guardianId,
            existingPersonId: candidate.guardianId == nil ? candidate.personId : nil,
            existingLabel: candidate.displayName,
            isPayer: !guardians.contains { $0.isPayer }
        )
        if let blank = guardians.firstIndex(where: \.isBlank) {
            guardians[blank] = draft
        } else if guardians.count < Self.maxGuardians {
            guardians.append(draft)
        }
        pendingConflict = nil
    }

    private func nonEmpty(_ text: String) -> String? {
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        return trimmed.isEmpty ? nil : trimmed
    }

    func request(photo: String? = nil) -> StudentSchemas.StudentCreate {
        let attaches: [StudentSchemas.GuardianAttach] = guardians.filter { !$0.isBlank }.enumerated().map { index, g in
            let link = StudentSchemas.LinkSettings(
                relationship: g.relationship, priority: index + 1, receivesAttendance: g.receivesAttendance,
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
            guardians: attaches, confirmations: confirmations(), photo: photo
        )
    }

    private func confirmations() -> StudentSchemas.Confirmations? {
        guard let conflict = pendingConflict else { return nil }
        let distinct: [String] = conflict.needs.contains("distinct_from") && confirmDistinct
            ? conflict.matches.compactMap { $0.student?.studentId } : []
        let shared: Bool? = conflict.needs.contains("shared_phone") && confirmSharedPhone ? true : nil
        guard !distinct.isEmpty || shared != nil else { return nil }
        return .init(distinctFrom: distinct.isEmpty ? nil : distinct, sharedPhone: shared)
    }

    func submit(photo: String? = nil) async {
        let body = request(photo: photo)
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
            if error.problem?.status == 409, !error.needs.isEmpty {
                pendingConflict = error
                confirmDistinct = false
                confirmSharedPhone = false
            } else {
                fieldErrors = error.fieldErrors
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

    init(page: StudentPageContext) {
        self.page = page
        _model = State(initialValue: EnrolStudentModel(service: page.service, canEnterPhone: page.access.contacts, canInvite: page.access.canInvite))
    }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s4) {
                StudentPageTitle(text: l10n.t("students-new-title"))
                if let failure = model.failure { MbBanner(kind: .error, text: failure.message(l10n)) }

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
                                primary: person.displayName, secondary: l10n.t("guardians-use-for-student"),
                                onTap: { model.linkCandidate(person) }
                            )
                        }
                    }

                    guardianSections
                    conflictSection

                    MbButton(l10n.t("students-submit-enrol"), size: .wide, loading: model.submitting, enabled: !photo.loading) {
                        Task { await model.submit(photo: photo.jpeg) }
                    }
                }
            }
            .padding(Tokens.Space.s4)
        }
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
            MbTextField(label: l10n.t("field-name-ar"), text: $model.nameAr, error: model.fieldErrors["name_ar"])
            ForEach(model.nameMatches, id: \.studentId) { student in
                MbListRow(primary: student.displayName, secondary: studentIsolate(student.schoolNumber),
                          onTap: { page.open(.StudentRecord, id: student.studentId) })
            }
            MbTextField(label: l10n.t("field-name-latin"), text: $model.nameLatin, kind: .ltr, error: model.fieldErrors["name_latin"])
            MbRadioGroup(
                legend: l10n.t("students-field-sex"),
                options: StudentSchemas.Sex.allCases.map { MbOption(id: $0.rawValue, label: StudentLabels.sex($0, l10n)) },
                selectedId: model.sex.rawValue
            ) { if let value = StudentSchemas.Sex(rawValue: $0) { model.sex = value } }
            MbTextField(
                label: l10n.t("students-field-dob"), text: $model.dateOfBirth, kind: .ltr,
                help: l10n.t("students-validation-dob"), error: model.fieldErrors["date_of_birth"], required: true
            )
            MbTextField(
                label: l10n.t("students-field-school-number"), text: $model.schoolNumber, kind: .ltr,
                help: l10n.t("students-school-number-help"), error: model.fieldErrors["school_number"]
            )
            MbSwitch(label: l10n.t("students-field-adult"), isOn: $model.adultLearner)
            MbRadioGroup(
                legend: l10n.t("students-field-status"),
                options: [StudentSchemas.StudentStatus.enrolled, .applicant].map {
                    MbOption(id: $0.rawValue, label: StudentLabels.status($0, sex: model.sex, l10n))
                },
                selectedId: model.status.rawValue
            ) { if let value = StudentSchemas.StudentCreate.StatusPayload(rawValue: $0) { model.status = value } }
        }
    }

    private var guardianSections: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s4) {
            StudentSectionTitle(text: l10n.t("students-section-guardians"))
            ForEach(model.guardians.indices, id: \.self) { index in
                StudentGuardianDraftSection(
                    index: index, draft: $model.guardians[index], canEnterPhone: model.canEnterPhone, canInvite: model.canInvite,
                    fieldErrors: model.fieldErrors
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
                MbBanner(kind: .warning, text: l10n.t("students-conflict-hint"))
                if conflict.needs.contains("distinct_from") {
                    ForEach(conflict.matches.compactMap(\.student), id: \.studentId) { match in
                        MbListRow(primary: match.displayName, secondary: studentIsolate(match.schoolNumber))
                    }
                    MbCheckbox(label: l10n.t("students-confirm-distinct"), isOn: $model.confirmDistinct)
                }
                if conflict.needs.contains("shared_phone") {
                    ForEach(conflict.matches.compactMap(\.guardian), id: \.guardianId) { match in
                        MbListRow(primary: match.displayName)
                    }
                    MbCheckbox(label: l10n.t("students-confirm-phone"), isOn: $model.confirmSharedPhone)
                }
            }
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

    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            StudentSectionTitle(text: l10n.t("guardians-section-n", digits.format(index + 1)))
            if let label = draft.existingLabel {
                MbBanner(
                    kind: .info,
                    text: l10n.t(draft.existingGuardianId != nil ? "guardians-existing-note" : "guardians-person-note", label)
                )
            } else {
                MbTextField(label: l10n.t("field-name-ar"), text: $draft.nameAr, error: fieldErrors["guardians.\(index).name_ar"])
                MbTextField(label: l10n.t("field-name-latin"), text: $draft.nameLatin, kind: .ltr)
                if canEnterPhone {
                    MbTextField(
                        label: l10n.t("guardians-field-phone"), text: $draft.phone, kind: .ltr,
                        help: l10n.t("guardians-phone-help"), error: fieldErrors["guardians.\(index).phone"]
                    )
                }
                MbTextField(
                    label: l10n.t("guardians-field-email"), text: $draft.email, kind: .ltr,
                    error: fieldErrors["guardians.\(index).email"]
                )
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
                relationshipError: fieldErrors["guardians.\(index).relationship"]
            )
        }
    }
}

/// Relationship, the three link flags and the desk verification document: the end of a guardian form.
struct StudentLinkSettingsFields: View {
    @Binding var relationship: StudentSchemas.Relationship
    @Binding var receivesAttendance: Bool
    @Binding var canSeeCharges: Bool
    @Binding var isPayer: Bool
    @Binding var document: StudentSchemas.VerificationDocument?
    var relationshipError: String?

    @Environment(\.l10n) private var l10n

    var body: some View {
        MbSelect(
            label: l10n.t("guardians-field-relationship"),
            options: StudentLabels.assignable.map { MbOption(id: $0.rawValue, label: StudentLabels.relationship($0, l10n)) },
            selectedId: relationship.rawValue, error: relationshipError
        ) { if let value = StudentSchemas.Relationship(rawValue: $0) { relationship = value } }
        MbCheckbox(label: l10n.t("guardians-flag-attendance"), isOn: $receivesAttendance)
        MbCheckbox(label: l10n.t("guardians-flag-charges"), isOn: $canSeeCharges)
        MbCheckbox(label: l10n.t("guardians-flag-payer"), isOn: $isPayer)
        MbSelect(
            label: l10n.t("guardians-verify-document"),
            options: [MbOption(id: "", label: l10n.t("status-none"))]
                + StudentSchemas.VerificationDocument.allCases.map { MbOption(id: $0.rawValue, label: StudentLabels.document($0, l10n)) },
            selectedId: document?.rawValue ?? ""
        ) { document = StudentSchemas.VerificationDocument(rawValue: $0) }
    }
}
