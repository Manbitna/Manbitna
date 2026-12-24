import OpenAPIRuntime
import SwiftUI

/// Student identity correction (Android `EditStudentScreen`; 002 T046; FR-001, FR-003; audited): loads the
/// record, and refuses a role that cannot edit it.
struct EditStudentPage: View {
    let page: StudentPageContext
    let studentId: String

    @State private var detail: StudentSchemas.StudentDetail?
    @State private var failure: StudentFailure?
    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme

    var body: some View {
        ScrollView {
            if let detail {
                if detail.permissions.canEdit {
                    EditStudentForm(page: page, initial: detail)
                } else {
                    MbEmptyState(text: l10n.t("problem-forbidden"), icon: "lock").frame(maxWidth: .infinity, minHeight: 320)
                }
            } else if let failure {
                MbBanner(kind: .error, text: failure.message(l10n)).padding(Tokens.Space.s4)
            } else {
                MbSkeleton().padding(Tokens.Space.s4)
            }
        }
        .background(theme.colors.bg)
        // A form: no pull, which would replace what is being typed (028 FR-037).
        .mbLoad(id: studentId, refreshable: false) { await load() }
    }

    private func load() async {
        do {
            detail = try await page.service.getStudent(studentId)
        } catch {
            if !error.cancelled { failure = error }
            page.report(error)
        }
    }
}

private struct EditStudentForm: View {
    let page: StudentPageContext
    let initial: StudentSchemas.StudentDetail

    @State private var nameAr: String
    @State private var nameLatin: String
    @State private var sex: StudentSchemas.Sex
    @State private var dob: String
    @State private var schoolNumber: String
    @State private var adultLearner: Bool
    @State private var reason = ""
    @State private var saving = false
    @State private var fieldErrors: [String: String] = [:]
    @State private var failure: StudentFailure?
    @Environment(\.l10n) private var l10n

    init(page: StudentPageContext, initial: StudentSchemas.StudentDetail) {
        self.page = page
        self.initial = initial
        _nameAr = State(initialValue: initial.summary.nameAr ?? "")
        _nameLatin = State(initialValue: initial.summary.nameLatin ?? "")
        _sex = State(initialValue: initial.sex ?? .male)
        _dob = State(initialValue: initial.summary.dateOfBirth ?? "")
        _schoolNumber = State(initialValue: initial.schoolNumber)
        _adultLearner = State(initialValue: initial.summary.adultLearner ?? false)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            StudentPageTitle(text: l10n.t("students-edit-title"))
            if let failure { MbBanner(kind: .error, text: failure.message(l10n)) }
            MbTextField(label: l10n.t("field-name-ar"), text: $nameAr, error: fieldErrors["name_ar"])
            MbTextField(label: l10n.t("field-name-latin"), text: $nameLatin, kind: .ltr, error: fieldErrors["name_latin"])
            MbRadioGroup(
                legend: l10n.t("students-field-sex"),
                options: StudentSchemas.Sex.allCases.map { MbOption(id: $0.rawValue, label: StudentLabels.sex($0, l10n)) },
                selectedId: sex.rawValue
            ) { if let value = StudentSchemas.Sex(rawValue: $0) { sex = value } }
            MbTextField(label: l10n.t("students-field-dob"), text: $dob, kind: .ltr, error: fieldErrors["date_of_birth"])
            MbTextField(
                label: l10n.t("students-field-school-number"), text: $schoolNumber, kind: .ltr, error: fieldErrors["school_number"]
            )
            MbSwitch(label: l10n.t("students-field-adult"), isOn: $adultLearner)
            MbTextArea(
                label: l10n.t("field-reason"), text: $reason, help: l10n.t("students-reason-help"),
                error: studentFieldError(fieldErrors["reason"], l10n)
            )
            MbButton(l10n.t("students-submit-save"), size: .wide, loading: saving) { Task { await save() } }
        }
        .padding(Tokens.Space.s4)
    }

    private func save() async {
        let latin = nameLatin.trimmingCharacters(in: .whitespacesAndNewlines)
        // An emptied Latin name is sent as null, which clears it; a name never set stays out of the request.
        let latinValue: OpenAPIValueContainer? = if !latin.isEmpty {
            try? OpenAPIValueContainer(unvalidatedValue: latin)
        } else if !(initial.summary.nameLatin ?? "").isEmpty {
            OpenAPIValueContainer(nilLiteral: ())
        } else {
            nil
        }
        let birth = studentAscii(dob)
        let number = studentAscii(schoolNumber)
        let why = reason.trimmingCharacters(in: .whitespacesAndNewlines)
        let body = StudentSchemas.StudentUpdate(
            nameAr: nameAr.trimmingCharacters(in: .whitespacesAndNewlines), nameLatin: latinValue, sex: sex,
            dateOfBirth: birth.isEmpty ? nil : birth, schoolNumber: number.isEmpty ? nil : number,
            adultLearner: adultLearner, reason: why.isEmpty ? nil : why
        )
        saving = true
        failure = nil
        fieldErrors = [:]
        defer { saving = false }
        do {
            _ = try await page.service.updateStudent(initial.studentId, body)
            page.back()
        } catch {
            fieldErrors = error.fieldErrors
            failure = error
            page.report(error)
        }
    }
}

/// Advisory duplicate review (Android `DuplicatesScreen`; 002 T116; US5, FR-014, research R7): two
/// records that may be one person, to mark as different people or to archive the extra one (no merge).
struct DuplicatesPage: View {
    let page: StudentPageContext

    private struct Pending: Sendable, Equatable {
        var pair: StudentSchemas.DuplicatePair
        var resolution: StudentSchemas.DuplicateStatus
    }

    @State private var pairs: [StudentSchemas.DuplicatePair] = []
    @State private var nextCursor: String?
    @State private var total = 0
    @State private var cut = false
    @State private var loading = false
    @State private var loaded = false
    @State private var failure: StudentFailure?
    @State private var pending: Pending?
    @State private var showDialog = false
    @State private var reason = ""
    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme

    var body: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 0) {
                StudentPageTitle(text: l10n.t("duplicates-title"))
                    .padding(.horizontal, Tokens.Space.s4).padding(.top, Tokens.Space.s3)
                Text(verbatim: l10n.t("duplicates-intro"))
                    .mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                    .padding(.horizontal, Tokens.Space.s4).padding(.vertical, Tokens.Space.s2)
                if let failure { MbBanner(kind: .error, text: failure.message(l10n)).padding(Tokens.Space.s4) }
                if pairs.isEmpty && loaded && failure == nil {
                    MbEmptyState(text: l10n.t("duplicates-empty"), icon: "users").frame(maxWidth: .infinity, minHeight: 280)
                }
                ForEach(pairs, id: \.studentA.studentId) { pair in pairView(pair) }
                if !pairs.isEmpty {
                    // The school counts up to 100, so the next page decides whether there is more.
                    MbDataFooter(
                        shown: pairs.count, total: max(total, pairs.count), more: nextCursor != nil, loadingMore: loading, cut: cut
                    ) { Task { await load(cursor: nextCursor) } }
                }
            }
        }
        .background(theme.colors.bg)
        .mbLoad { await load(cursor: nil) }
        .mbDialog(
            isPresented: $showDialog, title: l10n.t("duplicates-title"),
            message: pending.map { "\($0.pair.studentA.displayName) · \($0.pair.studentB.displayName)" } ?? "",
            confirmLabel: l10n.t("action-confirm"), cancelLabel: l10n.t("action-cancel"),
            destructive: pending?.resolution == .duplicateArchived, reasonRequired: true, reason: $reason,
            reasonLabel: l10n.t("field-reason-required")
        ) {
            if let pending { Task { await resolve(pending) } }
        }
    }

    private func pairView(_ pair: StudentSchemas.DuplicatePair) -> some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s1) {
            Text(verbatim: l10n.t(pair.basis.rawValue == "name_dob" ? "duplicates-basis-same" : "duplicates-basis-similar"))
                .mbText(theme.type.caption).foregroundStyle(theme.colors.fg2)
                .padding(.horizontal, Tokens.Space.s4)
            MbListRow(
                primary: pair.studentA.displayName, secondary: studentIsolate(pair.studentA.schoolNumber),
                onTap: { page.open(.StudentRecord, id: pair.studentA.studentId) }
            )
            MbListRow(
                primary: pair.studentB.displayName, secondary: studentIsolate(pair.studentB.schoolNumber),
                onTap: { page.open(.StudentRecord, id: pair.studentB.studentId) }
            )
            MbChipFlowLayout {
                MbButton(l10n.t("duplicates-distinct"), variant: .secondary) { ask(pair, .distinct) }
                MbButton(l10n.t("duplicates-archive-second"), variant: .danger) { ask(pair, .duplicateArchived) }
            }
            .padding(.horizontal, Tokens.Space.s4)
        }
        .padding(.vertical, Tokens.Space.s2)
    }

    private func ask(_ pair: StudentSchemas.DuplicatePair, _ resolution: StudentSchemas.DuplicateStatus) {
        reason = ""
        pending = Pending(pair: pair, resolution: resolution)
        showDialog = true
    }

    private func load(cursor: String?) async {
        loading = true
        failure = nil
        defer { loading = false }
        do {
            let result = try await page.service.listDuplicates(cursor: cursor)
            pairs = cursor == nil ? result.items : pairs + result.items
            nextCursor = result.nextCursor
            total = result.total ?? 0
            cut = result.truncated == true
            loaded = true
        } catch {
            if !error.cancelled { failure = error }
            page.report(error)
        }
    }

    private func resolve(_ item: Pending) async {
        guard studentReasonValid(reason) else { return }
        failure = nil
        do {
            try await page.service.resolveDuplicate(.init(
                studentAId: item.pair.studentA.studentId, studentBId: item.pair.studentB.studentId,
                resolution: item.resolution, reason: reason.trimmingCharacters(in: .whitespacesAndNewlines)
            ))
            pairs.removeAll {
                $0.studentA.studentId == item.pair.studentA.studentId && $0.studentB.studentId == item.pair.studentB.studentId
            }
            total -= 1
            pending = nil
        } catch {
            failure = error
            page.report(error)
        }
    }
}
