import Observation
import SwiftUI

/// What merging needs from the school (its model is tested with a stand-in).
protocol GuardianMergeService: Sendable {
    func guardianCandidates(query: String) async throws(StudentFailure) -> [StudentSchemas.GuardianCandidate]
    func reviewMerge(_ guardianId: String, into: String) async throws(StudentFailure) -> StudentSchemas.GuardianMergeReview
    func merge(_ guardianId: String, _ body: StudentSchemas.GuardianMerge) async throws(StudentFailure) -> StudentSchemas.GuardianDetail
    func getGuardian(_ guardianId: String) async throws(StudentFailure) -> StudentSchemas.GuardianDetail
}

/// Merging a duplicate guardian into the record the office keeps (002 FR-026; Android `MergeGuardianState`). It
/// cannot be undone from the app.
@Observable @MainActor
final class MergeGuardianModel {
    private(set) var candidates: [StudentSchemas.GuardianCandidate] = []
    private(set) var searched = ""
    private(set) var keep: StudentSchemas.GuardianCandidate?
    private(set) var review: StudentSchemas.GuardianMergeReview?
    var uniteFlags: Bool?
    var verified = false
    var document: StudentSchemas.VerificationDocument?
    var reason = ""
    private(set) var busy = false
    private(set) var failure: StudentFailure?
    /// The kept record, once the merge is done.
    private(set) var merged: String?

    private let service: any GuardianMergeService
    private let duplicateId: String

    init(service: any GuardianMergeService, duplicateId: String) {
        self.service = service
        self.duplicateId = duplicateId
    }

    /// The server asks what happens to the flags of a child both are linked to.
    var asksFlags: Bool { review?.children.contains { $0.flagsDiffer } == true || failure?.code == "merge_flags_differ" }
    var ready: Bool {
        review != nil && studentReasonValid(reason) && (!asksFlags || uniteFlags != nil) && (!verified || document != nil)
    }

    func search(_ query: String) async {
        let text = query.trimmingCharacters(in: .whitespacesAndNewlines)
        let found = text.count < 2 ? [] : ((try? await service.guardianCandidates(query: text)) ?? [])
        guard !Task.isCancelled else { return }
        candidates = found.filter { $0.guardianId != nil && $0.guardianId != duplicateId }
        searched = text
    }

    func choose(_ candidate: StudentSchemas.GuardianCandidate) async {
        guard let id = candidate.guardianId, !busy else { return }
        busy = true
        failure = nil
        defer { busy = false }
        do {
            review = try await service.reviewMerge(duplicateId, into: id)
            keep = candidate
        } catch {
            failure = error
        }
    }

    func chooseAnother() {
        keep = nil
        review = nil
        uniteFlags = nil
        failure = nil
    }

    /// Merges once. When no answer came back, or the school says it is merged already, the duplicate's own record
    /// says into whom: the same person means this merge is done.
    func merge() async {
        guard !busy, merged == nil, ready, let into = keep?.guardianId else { return }
        let body = StudentSchemas.GuardianMerge(
            intoGuardianId: into, reason: reason.trimmingCharacters(in: .whitespacesAndNewlines),
            uniteFlags: asksFlags ? uniteFlags : nil, verificationDocument: verified ? document : nil
        )
        busy = true
        failure = nil
        defer { busy = false }
        do {
            _ = try await service.merge(duplicateId, body)
            merged = into
        } catch {
            if error.unanswered || error.code == "guardian_merged",
               let record = try? await service.getGuardian(duplicateId), record.value2.mergedInto?.guardianId == into {
                merged = into
            } else {
                failure = error
            }
        }
    }
}

struct MergeGuardianSheet: View {
    let page: StudentPageContext
    let duplicate: StudentSchemas.GuardianDetail
    let onMerged: (String) -> Void

    @State private var model: MergeGuardianModel
    @State private var query = ""
    @State private var asking = false
    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme
    @Environment(\.schoolDigits) private var digits

    init(page: StudentPageContext, duplicate: StudentSchemas.GuardianDetail, onMerged: @escaping (String) -> Void) {
        self.page = page
        self.duplicate = duplicate
        self.onMerged = onMerged
        _model = State(initialValue: MergeGuardianModel(service: page.service, duplicateId: duplicate.guardianId))
    }

    private var keptName: String { model.keep?.displayName ?? "" }
    private var keptChildren: String {
        model.keep.map { childrenLine($0.childrenNames ?? [], $0.childrenCount ?? 0, l10n, digits) } ?? ""
    }

    var body: some View {
        Group {
            if let review = model.review {
                StudentSheetBody { reviewed(review) } footer: {
                    VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                        if let failure = model.failure {
                            MbBanner(kind: .error, text: ([failure.message(l10n)] + failure.fieldErrors.values).joined(separator: " "))
                        }
                        MbSheetButtons(confirm: l10n.t("guardians-merge-confirm"), loading: model.busy, enabled: model.ready) { asking = true }
                    }
                }
            } else {
                StudentSheetBody { searching }
            }
        }
        // Both people, what moves, and that it cannot be undone.
        .alert(l10n.t("guardians-merge-sure", duplicate.displayName, keptName), isPresented: $asking) {
            Button(l10n.t("guardians-merge-confirm"), role: .destructive) { Task { await model.merge() } }
            Button(l10n.t("action-back"), role: .cancel) {}
        } message: {
            Text(verbatim: sentence)
        }
        .onChange(of: model.merged) { _, kept in if let kept { onMerged(kept) } }
        .onChange(of: model.failure) { _, failure in if let failure { page.report(failure) } }
    }

    private var sentence: String {
        let children = model.review?.children ?? []
        let moving = children.isEmpty ? l10n.t("guardians-merge-no-children")
            : l10n.t("guardians-merge-children") + ": " + children.map(Self.name).joined(separator: "، ")
        // Two copies often carry one name: the children tell them apart.
        return [
            moving, l10n.t("guardians-merge-keep") + ": " + keptName + " · " + keptChildren,
            l10n.t("guardians-merge-intro"), l10n.t("guardians-merge-final"),
        ].joined(separator: "\n\n")
    }

    private static func name(_ child: StudentSchemas.GuardianMergeReview.ChildrenPayloadPayload) -> String {
        if let ar = child.nameAr, !ar.isEmpty { return ar }
        return child.nameLatin ?? ""
    }

    @ViewBuilder private var searching: some View {
        Text(verbatim: l10n.t("guardians-merge-intro")).mbText(theme.type.body).foregroundStyle(theme.colors.fg)
        if let failure = model.failure { MbBanner(kind: .error, text: failure.message(l10n)) }
        MbSearchField(label: l10n.t("guardians-merge-search"), query: $query, loading: model.busy, clearLabel: l10n.t("action-close"))
            .task(id: query) {
                try? await Task.sleep(for: .milliseconds(300))
                guard !Task.isCancelled else { return }
                await model.search(query)
            }
        ForEach(model.candidates, id: \.personId) { candidate in
            GuardianCandidateRow(candidate: candidate) { Task { await model.choose(candidate) } }
        }
        if model.searched.count >= 2 && model.candidates.isEmpty {
            MbEmptyState(text: l10n.t("guardians-directory-empty"), icon: "users")
        }
    }

    @ViewBuilder private func reviewed(_ review: StudentSchemas.GuardianMergeReview) -> some View {
        Text(verbatim: l10n.t("guardians-merge-intro")).mbText(theme.type.body).foregroundStyle(theme.colors.fg)
        StudentSectionTitle(text: l10n.t("guardians-merge-keep"))
        MbListRow(
            primary: keptName, secondary: keptChildren, trailingIsAction: true,
            trailing: { MbButton(l10n.t("guardians-merge-other"), variant: .quiet) { model.chooseAnother() } }
        )
        StudentSectionTitle(text: l10n.t("guardians-merge-children"))
        if review.children.isEmpty {
            Text(verbatim: l10n.t("guardians-merge-no-children")).mbText(theme.type.body).foregroundStyle(theme.colors.fg)
        }
        ForEach(review.children, id: \.studentId) { child in
            MbListRow(primary: "\(Self.name(child)) · \(StudentLabels.relationship(child.relationship, l10n))", secondary: note(child))
        }
        if review.duplicateHasAccount { MbBanner(kind: .warning, text: l10n.t("guardians-merge-account")) }
        if review.pendingInvitation { MbBanner(kind: .warning, text: l10n.t("guardians-merge-invitation")) }
        if let owed = review.outstanding, owed > 0 {
            MbBanner(kind: .warning, text: l10n.t("guardians-merge-balance", TuitionFormat(context: TuitionContext(page.app), l10n: l10n).amount(Int64(owed))))
        }
        if model.asksFlags {
            MbRadioGroup(
                legend: l10n.t("guardians-merge-unite"),
                options: [
                    MbOption(id: "yes", label: l10n.t("guardians-merge-unite-yes")), MbOption(id: "no", label: l10n.t("guardians-merge-unite-no")),
                ],
                selectedId: model.uniteFlags.map { $0 ? "yes" : "no" }, required: true
            ) { model.uniteFlags = $0 == "yes" }
        }
        if !review.children.isEmpty {
            MbCheckbox(label: l10n.t("guardians-merge-verify"), isOn: $model.verified)
            MbFieldMessage(text: l10n.t("guardians-merge-verify-help"))
            if model.verified {
                MbRadioGroup(
                    legend: l10n.t("guardians-verify-document"),
                    options: StudentSchemas.VerificationDocument.allCases.map { MbOption(id: $0.rawValue, label: StudentLabels.document($0, l10n)) },
                    selectedId: model.document?.rawValue, required: true
                ) { model.document = StudentSchemas.VerificationDocument(rawValue: $0) }
            }
        }
        MbTextArea(label: l10n.t("field-reason-required"), text: $model.reason, error: model.failure?.fieldErrors["reason"], required: true)
    }

    /// What moves with the link, or that only the copy's link ends.
    private func note(_ child: StudentSchemas.GuardianMergeReview.ChildrenPayloadPayload) -> String {
        if child.shared { return l10n.t("guardians-merge-shared") }
        return [
            child.flags.receivesAttendance == true ? l10n.t("guardians-flag-attendance") : nil,
            child.flags.canSeeCharges == true ? l10n.t("guardians-flag-charges") : nil,
            child.flags.isPayer == true ? l10n.t("guardians-flag-payer") : nil,
        ].compactMap { $0 }.joined(separator: " · ")
    }
}
