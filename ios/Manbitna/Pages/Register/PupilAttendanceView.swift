import Observation
import SwiftUI

/// One pupil's attendance with the correction history and, for the office with contact access, the earlier
/// contact attempts (P39; Android `PupilAttendanceScreen`, 004 US4 T121, US6 T143).
@Observable @MainActor
final class PupilAttendanceModel {
    private(set) var history: PupilHistory?
    private(set) var attempts: [ContactAttemptRow] = []
    private(set) var problem: APIError?

    private let reader: RegisterReader
    private let withContactAttempts: Bool

    init(reader: RegisterReader, withContactAttempts: Bool) {
        self.reader = reader
        self.withContactAttempts = withContactAttempts
    }

    func load(_ studentId: String) async {
        problem = nil
        do throws(APIError) {
            history = try await reader.attendance(studentId: studentId)
        } catch {
            problem = error
            return
        }
        guard withContactAttempts else { return }
        // The contact section is an extra: a refusal leaves it empty, never the history.
        attempts = (try? await reader.contactAttempts(studentId: studentId)) ?? []
    }
}

struct PupilAttendancePage: View {
    let context: PageContext
    let studentId: String

    @State private var model: PupilAttendanceModel?

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    init(context: PageContext, studentId: String) {
        self.context = context
        self.studentId = studentId
        let access = context.app.access
        let showContacts = access?.office == true && access?.contacts == true
        _model = State(initialValue: context.app.context.map {
            PupilAttendanceModel(reader: RegisterReader(api: context.app.api, membershipId: $0.membershipId), withContactAttempts: showContacts)
        })
    }

    private var monthNames: String? { context.app.context?.school.monthNames }
    private var showContacts: Bool { context.app.access?.office == true && context.app.access?.contacts == true }

    var body: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 0) {
                content
            }
        }
        .background(theme.colors.bg)
        .mbLoad(id: studentId, owner: model) { await model?.load(studentId); return model?.problem == nil }
    }

    @ViewBuilder private var content: some View {
        if let history = model?.history {
            Text(verbatim: history.name)
                .mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                .padding(Tokens.Space.s4)
            // 059: the absences the family announced; never for a teacher, who is not told why (FR-013).
            if context.app.access?.allows(.PupilAbsences) == true {
                MbButton(l10n.t("absence-notice-title"), variant: .secondary, icon: "calendar", size: .wide) {
                    context.open(SchoolRoute(.PupilAbsences, id: studentId))
                }
                .padding(.horizontal, Tokens.Space.s4).padding(.bottom, Tokens.Space.s2)
                .accessibilityIdentifier("pupil.absences")
            }
            ForEach(history.rows) { row in
                MbListRow(
                    primary: "\(row.groupLabel) · \(isolate(dayLabel(row.date)))",
                    secondary: row.corrections.isEmpty ? nil : row.corrections.map { "\($0.by): \($0.reason)" }.joined(separator: " | "),
                    leading: { EmptyView() },
                    trailing: {
                        MbStatusChip(kind: MbStatusKind(mark: row.mark.uiMark), label: MbAttendanceWords.localized(l10n).label(of: row.mark.uiMark))
                    }
                )
            }
            if showContacts { contactAttempts }
        } else if let problem = model?.problem {
            MbBanner(
                kind: .error, text: problem.userMessage(l10n), actionLabel: l10n.t("sync-retry"),
                onAction: { Task { await model?.load(studentId) } }
            )
            .padding(Tokens.Space.s4)
        } else {
            MbSkeleton(rows: 4).padding(Tokens.Space.s4)
        }
    }

    @ViewBuilder private var contactAttempts: some View {
        Text(verbatim: l10n.t("contact-attempts-title"))
            .mbText(theme.type.heading).foregroundStyle(theme.colors.fg)
            .accessibilityAddTraits(.isHeader)
            .padding(.horizontal, Tokens.Space.s4).padding(.top, Tokens.Space.s5).padding(.bottom, Tokens.Space.s2)
        if let attempts = model?.attempts, !attempts.isEmpty {
            ForEach(attempts) { attempt in
                MbListRow(
                    primary: l10n.t(attempt.outcome.map { "contact-outcome-\($0)" } ?? "contact-called"),
                    secondary: "\(attempt.startedBy) · \(moment(attempt.startedAt))",
                    leading: { EmptyView() }, trailing: { EmptyView() }
                )
            }
        } else {
            Text(verbatim: l10n.t("contact-attempts-empty"))
                .mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                .padding(.horizontal, Tokens.Space.s4)
        }
    }

    private func dayLabel(_ iso: String) -> String {
        LocalDate(iso: iso).map { formatDayDate($0, language: l10n.language.rawValue, monthNames: monthNames, digits: digits) }
            ?? digits.format(iso)
    }

    private func moment(_ timestamp: String) -> String {
        formatMoment(
            timestamp, zone: context.app.context?.school.timezone ?? "", language: l10n.language.rawValue,
            monthNames: monthNames, digits: digits
        )
    }
}
