import SwiftUI

/// Correction of one pupil's mark (P38; Android `CorrectionSheet`, 004 T109, T121, 015 FR-036). It names the
/// pupil and the mark the school has, starts with no replacement chosen (a pupil is never marked present by
/// opening and confirming), needs a different mark and a reason, and shows a refusal beside the button: a
/// mark someone else changed, a closed window, a lost connection. Success returns to the register, where
/// the pupil's row shows the new mark with its "corrected" flag.
struct CorrectionPage: View {
    let context: PageContext
    let sessionId: String
    let studentId: String

    @State private var model: RegisterModel?
    @State private var reason = ""
    @State private var chosen: RegisterMark?
    @State private var tried = false
    @State private var saving = false

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    init(context: PageContext, sessionId: String, studentId: String) {
        self.context = context
        self.sessionId = sessionId
        self.studentId = studentId
        _model = State(initialValue: RegisterModel.make(app: context.app))
    }

    var body: some View {
        ScrollView {
            content.padding(Tokens.Space.s4)
        }
        .scrollDismissesKeyboard(.interactively)
        .background(theme.colors.bg)
        // A correction form: no pull (028 FR-037).
        .mbLoad(id: context.app.offline.contentRevision, refreshable: false) { await load() }
    }

    private func load() async {
        guard let model, !context.app.isOffline else { return }
        // The register is read fresh: the pupil and the mark on record come from the school.
        await model.open(sessionId)
    }

    @ViewBuilder private var content: some View {
        if context.app.isOffline {
            MbEmptyState(text: l10n.t("android-school-work-unavailable"))
        } else if let model, let register = model.register, register.session.id == sessionId {
            if let entry = register.roster.first(where: { $0.studentId == studentId }), register.can.correct {
                form(model: model, register: register, entry: entry)
            } else {
                MbEmptyState(text: l10n.t("problem-forbidden"), icon: "lock")
            }
        } else if let problem = model?.problem {
            MbBanner(
                kind: .error, text: problem.userMessage(l10n), actionLabel: l10n.t("sync-retry"),
                onAction: { Task { await load() } }
            )
        } else {
            MbSkeleton(rows: 3)
        }
    }

    private func form(model: RegisterModel, register: RegisterSnapshot, entry: RosterPupil) -> some View {
        let words = registerWords(register.labels, l10n)
        let from = model.marks[studentId] ?? entry.mark
        // Only who may excuse an absence is offered it (FR-029).
        let choices = RegisterMark.allCases.filter { $0 != from && !($0 == .excused && from == .absent && register.can.excuse != true) }
        // A mark this phone could not send is chosen already (FR-030); the reason is still asked for.
        let proposed = model.proposedCorrections.first { $0.studentId == studentId }?.proposedMark
        let selected = (chosen ?? proposed).flatMap { choices.contains($0) ? $0 : nil }
        let reasonOK = reason.trimmingCharacters(in: .whitespacesAndNewlines).count >= MbDialog.minimumReasonLength
        return VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            // Who and what is being corrected: the pupil's whole name and the mark on record.
            VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                Text(verbatim: entry.name).mbText(theme.type.heading).foregroundStyle(theme.colors.fg)
                    .accessibilityAddTraits(.isHeader)
                HStack(spacing: Tokens.Space.s2) {
                    Text(verbatim: l10n.t("register-correct-current")).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                    MbStatusChip(kind: MbStatusKind(mark: from?.uiMark), label: words.label(of: from?.uiMark))
                }
            }
            .padding(Tokens.Space.s4)
            .frame(maxWidth: .infinity, alignment: .leading)
            .mbCard()
            .accessibilityElement(children: .combine)
            MbRadioGroup(
                legend: l10n.t("register-correct-replacement"),
                options: choices.map { MbOption(id: $0.rawValue, label: words.label(of: $0.uiMark)) },
                selectedId: selected?.rawValue
            ) { chosen = RegisterMark(rawValue: $0) }
            if tried && selected == nil {
                MbFieldMessage(text: l10n.t("register-correct-choose"), isError: true)
            }
            MbTextArea(
                label: l10n.t("register-correct-reason"), text: $reason, maxChars: 280,
                error: tried && !reasonOK ? l10n.t("android-correction-reason-required") : nil, required: true
            )
            if let problem = model.problem {
                MbBanner(kind: .error, text: refusalText(problem, words: words))
            }
            MbButton(l10n.t("register-correct-save"), size: .wide, loading: saving) {
                tried = true
                guard let replacement = selected, reasonOK else { return }
                saving = true
                Task {
                    let saved = await model.correct(sessionId: sessionId, studentId: studentId, from: from, to: replacement, reason: reason)
                    if saved {
                        // Read the register back so the row shows the correction the school recorded.
                        context.app.offline.registersChanged()
                        context.back()
                    }
                    saving = false
                }
            }
            .accessibilityIdentifier("correction-save")
        }
    }

    /// The words for a refused correction; the school's `current_mark` is named when it came with the refusal.
    private func refusalText(_ error: APIError, words: MbAttendanceWords) -> String {
        guard case .problem(let problem) = error else { return error.userMessage(l10n) }
        if problem.code == "mark_changed" {
            let base = l10n.t("problem-mark-changed")
            guard let current = problem.errors?["current_mark"], let mark = MbAttendanceMark(code: current) else { return base }
            return "\(base) \(l10n.t("register-correct-current")): \(words.label(of: mark))"
        }
        if problem.code == "excuse_not_permitted" { return l10n.t("register-excuse-refused", words.absent, words.excused) }
        if problem.code == "correction_window_closed" || problem.status == 423 { return l10n.t("problem-correction-window-closed") }
        if problem.code == "register_not_submitted" { return l10n.t("problem-register-not-submitted") }
        if problem.code == "reason_required" && problem.title.isEmpty { return l10n.t("android-correction-reason-required") }
        return error.userMessage(l10n)
    }
}
