import Attendance004
import Observation
import OpenAPIRuntime
import SwiftUI

/// One call to a guardian from a record, as one contact attempt (015 FR-028, research R13): the attempt
/// is started at the school, the phone's dialler opens on its `tel:` link, and when the app is active
/// again the person says how it went. The attempt references the number; it never stores it.
@Observable @MainActor
final class StudentCallModel {
    enum Phase: Equatable {
        case ready, starting, dialing, asking, saving, saved
    }

    /// The four outcomes of 004 `ContactOutcome`, in the order the follow-up screen offers them.
    static let outcomes = ["reached", "no_answer", "wrong_number", "left_message"]

    private(set) var phase = Phase.ready
    private(set) var failure: StudentFailure?
    var outcome: String?

    private let start: @Sendable (_ clientId: String) async throws(StudentFailure) -> (attemptId: String, tel: String?)
    private let record: @Sendable (_ attemptId: String, _ outcome: String) async throws(StudentFailure) -> Void
    /// Stable for this sheet, so a second tap on Call is the same attempt (the school answers the same one).
    private let clientId = UUID().uuidString.lowercased()
    private var attemptId: String?

    init(
        start: @escaping @Sendable (_ clientId: String) async throws(StudentFailure) -> (attemptId: String, tel: String?),
        record: @escaping @Sendable (_ attemptId: String, _ outcome: String) async throws(StudentFailure) -> Void
    ) {
        self.start = start
        self.record = record
    }

    /// Starts the attempt and returns the `tel:` link to open; nil when the school refused.
    func startCall(fallbackNumber: String) async -> URL? {
        guard phase == .ready || phase == .dialing else { return nil }
        phase = .starting
        failure = nil
        do {
            let started = try await start(clientId)
            attemptId = started.attemptId
            phase = .dialing
            return URL(string: started.tel ?? "tel:\(fallbackNumber)")
        } catch {
            failure = error
            phase = .ready
            return nil
        }
    }

    /// The app is active again after the dialler: the outcome is asked for.
    func becameActive() {
        if phase == .dialing { phase = .asking }
    }

    func saveOutcome() async {
        guard phase == .asking, let attemptId, let outcome else { return }
        phase = .saving
        failure = nil
        do {
            try await record(attemptId, outcome)
            phase = .saved
        } catch {
            failure = error
            phase = .asking
        }
    }
}

extension StudentCallModel {
    /// The model of the school's 004 follow-up operations for one student and guardian.
    static func live(_ page: StudentPageContext, studentId: String, guardianId: String) -> StudentCallModel {
        let client = page.app.api.attendance
        let membershipId = page.membershipId
        return StudentCallModel(
            start: { clientId throws(StudentFailure) in
                do {
                    let output = try await client.startContactAttempt(
                        path: .init(membershipId: membershipId, studentId: studentId),
                        body: .json(.init(clientId: clientId, guardianId: guardianId, purpose: .other))
                    )
                    let started: Attendance004.Components.Schemas.ContactAttemptStarted
                    switch output {
                    case .created(let created): started = try created.body.json
                    case .ok(let ok): started = try ok.body.json
                    default: throw StudentFailure(api: .transport(.unrecognized))
                    }
                    return (started.attempt.id, started.tel)
                } catch { throw StudentFailure(error) }
            },
            record: { attemptId, outcome throws(StudentFailure) in
                do {
                    guard let value = Attendance004.Components.Schemas.ContactOutcome(rawValue: outcome) else {
                        throw StudentFailure(api: .transport(.unrecognized))
                    }
                    _ = try await client.recordContactOutcome(
                        path: .init(membershipId: membershipId, attemptId: attemptId),
                        body: .json(.init(outcome: value))
                    ).ok
                } catch { throw StudentFailure(error) }
            }
        )
    }
}

/// Two-tap guardian call sheet (Android `CallSheet` and `MbCallSheet`; 002 US2-2, FR-011, SC-004): the
/// relationship and name before dialling, the number in a left-to-right isolate with its verification,
/// then the outcome once the person is back. Only for a link that carries a revealed number.
struct StudentCallSheet: View {
    let page: StudentPageContext
    let studentId: String
    let guardianId: String
    let guardianName: String
    let relationshipLabel: String
    let phoneE164: String
    let phoneDisplay: String
    let phoneVerified: Bool
    let onClose: () -> Void

    @State private var model: StudentCallModel
    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme
    @Environment(\.openURL) private var openURL
    @Environment(\.scenePhase) private var scenePhase

    init(
        page: StudentPageContext, studentId: String, guardianId: String, guardianName: String,
        relationshipLabel: String, phoneE164: String, phoneDisplay: String, phoneVerified: Bool,
        model: StudentCallModel? = nil, // 040 behaviour notes: a note's call records its outcome on the note
        onClose: @escaping () -> Void
    ) {
        self.page = page
        self.studentId = studentId
        self.guardianId = guardianId
        self.guardianName = guardianName
        self.relationshipLabel = relationshipLabel
        self.phoneE164 = phoneE164
        self.phoneDisplay = phoneDisplay
        self.phoneVerified = phoneVerified
        self.onClose = onClose
        _model = State(initialValue: model ?? StudentCallModel.live(page, studentId: studentId, guardianId: guardianId))
    }

    var body: some View {
        StudentSheetBody {
            Text(verbatim: l10n.t("call-sheet-who", relationshipLabel, guardianName))
                .mbText(theme.type.heading).foregroundStyle(theme.colors.fg)
            Text(verbatim: phoneDisplay)
                .mbText(theme.type.title).foregroundStyle(theme.colors.fg)
                .monospacedDigit()
                .environment(\.layoutDirection, .leftToRight)
                .frame(maxWidth: .infinity, alignment: .leading)
            MbStatusChip(kind: .neutral, label: l10n.t(phoneVerified ? "number-verified" : "number-unverified"))
            if let failure = model.failure { MbBanner(kind: .error, text: failure.message(l10n)) }
            switch model.phase {
            case .ready, .starting, .dialing: calling
            case .asking, .saving: asking
            case .saved:
                MbBanner(kind: .success, text: l10n.t("contact-saved-toast"))
                MbButton(l10n.t("call-sheet-close"), variant: .secondary, size: .wide, action: onClose)
            }
        }
        .onChange(of: scenePhase) { _, phase in
            if phase == .active { model.becameActive() }
        }
        .onChange(of: model.failure) { _, failure in
            if let failure { page.report(failure) }
        }
    }

    @ViewBuilder private var calling: some View {
        MbButtonRow {
            MbButton(l10n.t("call-sheet-close"), variant: .secondary, size: .wide, action: onClose)
            MbButton(
                l10n.t("call-action"), icon: "phone", size: .wide, loading: model.phase == .starting,
                enabled: model.phase != .starting
            ) {
                Task {
                    if let url = await model.startCall(fallbackNumber: phoneE164) { openURL(url) }
                }
            }
            .accessibilityLabel(l10n.t("call-action-aria", guardianName))
        }
    }

    @ViewBuilder private var asking: some View {
        MbBanner(kind: .info, text: l10n.t("contact-pending-outcome"))
        MbRadioGroup(
            legend: l10n.t("contact-outcome-label"),
            options: StudentCallModel.outcomes.map { MbOption(id: $0, label: l10n.t("contact-outcome-\($0)")) },
            selectedId: model.outcome
        ) { model.outcome = $0 }
        MbButtonRow {
            MbButton(l10n.t("call-sheet-close"), variant: .secondary, size: .wide, action: onClose)
            MbButton(
                l10n.t("contact-outcome-save"), size: .wide, loading: model.phase == .saving,
                enabled: model.outcome != nil && model.phase == .asking
            ) {
                Task { await model.saveOutcome() }
            }
        }
    }
}
