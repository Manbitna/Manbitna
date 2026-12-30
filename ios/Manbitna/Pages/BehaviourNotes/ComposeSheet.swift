import Observation
import SwiftUI

// 040 behaviour notes US1/US4 (FR-002, FR-005 to FR-011): the compose sheet. Step 1: kind, motives (as many as
// apply, «أخرى» asks for text), optional text up to 280 characters. Step 2: who receives it (no default), the
// family's copy child by child, and the generic push line. The school words every kind and motive per pupil.

/// What became of a send.
enum ComposeOutcome: Equatable, Sendable {
    case sent
    /// Kept on the phone; leaves with the register when the connection is back.
    case queued
    case failed(APIError)
}

/// Each pupil's compose words, kept in memory for the session so a register opened online can still note a pupil
/// after the connection drops (the school words presets per pupil, so nothing is worded on the phone).
@MainActor
final class BehaviourComposeCache {
    static let shared = BehaviourComposeCache()
    private var entries: [String: BehaviourWire.Compose] = [:]

    private func key(_ membershipId: String, _ studentId: String) -> String { "\(membershipId)/\(studentId)" }

    func get(_ membershipId: String, _ studentId: String) -> BehaviourWire.Compose? { entries[key(membershipId, studentId)] }

    func set(_ membershipId: String, _ studentId: String, _ compose: BehaviourWire.Compose) {
        entries[key(membershipId, studentId)] = compose
    }

    /// The school's answer, remembered; without a connection the remembered one (nil when none).
    func load(_ service: BehaviourService, studentId: String) async throws(APIError) -> BehaviourWire.Compose {
        do throws(APIError) {
            let compose = try await service.compose(studentId: studentId)
            set(service.membershipId, studentId, compose)
            return compose
        } catch {
            if error.isRetryable, let kept = get(service.membershipId, studentId) { return kept }
            throw error
        }
    }

    /// Fetches the pupils not remembered yet, one after the other; stops at the first failure.
    func prefetch(_ service: BehaviourService, studentIds: [String]) async {
        for id in studentIds where get(service.membershipId, id) == nil {
            if Task.isCancelled { return }
            do throws(APIError) { _ = try await load(service, studentId: id) } catch { return }
        }
    }
}

@Observable @MainActor
final class BehaviourComposeModel {
    enum Step: Equatable { case content, audience }

    static let maxText = 280

    let studentIds: [String]
    let groupId: String?
    private(set) var step = Step.content
    /// The first pupil's words (kinds and motive labels); each family's copy is worded for its own child.
    private(set) var compose: BehaviourWire.Compose?
    private(set) var loadFailure: APIError?
    private(set) var loading = false
    private(set) var kind: BehaviourWire.Kind?
    private(set) var motives: [String] = []
    var text = ""
    var audience: BehaviourWire.Audience?
    private(set) var previews: [BehaviourWire.FamilyCopy] = []
    var previewIndex = 0
    private(set) var sending = false
    private(set) var failure: APIError?
    /// Shown once the person tried to go on with something missing.
    private(set) var triedNext = false
    private(set) var triedSend = false
    /// One id per pupil for the life of the sheet: a second tap or a replay is the same note (FR-003).
    let clientNoteIds: [String: String]

    private let load: @MainActor (String) async throws(APIError) -> BehaviourWire.Compose
    private let preview: @MainActor (BehaviourWire.NewNotes) async throws(APIError) -> [BehaviourWire.FamilyCopy]
    private let submit: @MainActor (BehaviourWire.NewNotes) async -> ComposeOutcome

    init(
        studentIds: [String], groupId: String?,
        load: @escaping @MainActor (String) async throws(APIError) -> BehaviourWire.Compose,
        preview: @escaping @MainActor (BehaviourWire.NewNotes) async throws(APIError) -> [BehaviourWire.FamilyCopy],
        submit: @escaping @MainActor (BehaviourWire.NewNotes) async -> ComposeOutcome
    ) {
        self.studentIds = studentIds
        self.groupId = groupId
        self.load = load
        self.preview = preview
        self.submit = submit
        clientNoteIds = Dictionary(uniqueKeysWithValues: studentIds.map { ($0, UUIDv7.string()) })
    }

    func start() async {
        guard compose == nil, let first = studentIds.first else { return }
        loading = true
        defer { loading = false }
        do throws(APIError) {
            compose = try await load(first)
            loadFailure = nil
        } catch {
            loadFailure = error
        }
    }

    /// Without a connection and without the pupil's words on the phone, nothing can be written.
    var needsConnection: Bool { compose == nil && (loadFailure?.isRetryable ?? false) }

    var kindChoices: [BehaviourWire.Compose.KindsPayloadPayload] { compose?.kinds ?? [] }
    var motiveChoices: [BehaviourWire.Motive] { kindChoices.first { $0.kind == kind }?.motives ?? [] }

    /// Another kind has other motives: the chosen ones go.
    func choose(_ kind: BehaviourWire.Kind) {
        guard self.kind != kind else { return }
        self.kind = kind
        motives = []
    }

    func toggle(_ motive: String) {
        if let i = motives.firstIndex(of: motive) { motives.remove(at: i) } else { motives.append(motive) }
    }

    /// «أخرى» makes the text required (FR-006).
    var needsText: Bool { motiveChoices.contains { $0.other && motives.contains($0.key) } }
    private var trimmed: String { text.trimmingCharacters(in: .whitespacesAndNewlines) }
    var motivesMissing: Bool { motives.isEmpty }
    var textInvalid: Bool { (needsText && trimmed.isEmpty) || text.count > Self.maxText }
    var canGoOn: Bool { kind != nil && !motivesMissing && !textInvalid }

    var request: BehaviourWire.NewNotes? {
        guard let kind, let audience, !motives.isEmpty else { return nil }
        return BehaviourWire.NewNotes(
            notes: studentIds.map { .init(clientNoteId: clientNoteIds[$0] ?? UUIDv7.string(), studentId: $0) },
            kind: kind, motives: motives, text: trimmed.isEmpty ? nil : trimmed, audience: audience, groupId: groupId
        )
    }

    var reachesFamily: Bool { audience == .guardians || audience == .both }

    func next() async {
        triedNext = true
        guard canGoOn else { return }
        step = .audience
        failure = nil
    }

    func back() {
        step = .content
        previews = []
    }

    /// The family's copy per pupil, read again when the audience changes (writes nothing).
    func choose(_ audience: BehaviourWire.Audience) async {
        self.audience = audience
        previews = []
        previewIndex = 0
        guard reachesFamily, let request else { return }
        previews = (try? await preview(request)) ?? []
    }

    /// Sends once; returns the outcome, nil when something is missing.
    func send() async -> ComposeOutcome? {
        triedSend = true
        guard !sending, canGoOn, let request else { return nil }
        sending = true
        failure = nil
        defer { sending = false }
        let outcome = await submit(request)
        if case .failed(let error) = outcome { failure = error }
        return outcome
    }
}

extension BehaviourComposeModel {
    /// Online only (a group's selection, a student record): the school answers or the sheet says why.
    static func live(_ service: BehaviourService, studentIds: [String], groupId: String?) -> BehaviourComposeModel {
        BehaviourComposeModel(
            studentIds: studentIds, groupId: groupId,
            load: { id throws(APIError) in try await BehaviourComposeCache.shared.load(service, studentId: id) },
            preview: { request throws(APIError) in try await service.preview(request) },
            submit: { request in
                do throws(APIError) {
                    _ = try await service.send(request)
                    return .sent
                } catch {
                    return .failed(error)
                }
            }
        )
    }
}

/// The sheet's content (inside `mbBottomSheet`).
struct ComposeSheet: View {
    let model: BehaviourComposeModel
    /// The sheet closes with what happened (the caller shows the toast).
    let onDone: (ComposeOutcome) -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits
    @Environment(\.schoolName) private var schoolName

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            if let compose = model.compose {
                Text(verbatim: model.studentIds.count > 1
                    ? digits.format(l10n.t("behaviour-compose-about-many", model.studentIds.count))
                    : l10n.t("behaviour-compose-about", compose.studentName))
                    .mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                switch model.step {
                case .content: content
                case .audience: audienceStep(compose)
                }
            } else if model.needsConnection {
                MbBanner(kind: .warning, text: l10n.t("offline-issue-offline"))
                    .accessibilityIdentifier("behaviour.compose.offline")
            } else if let failure = model.loadFailure {
                MbBanner(kind: .error, text: BehaviourWords.failure(failure, l10n))
            } else {
                MbSkeleton(rows: 3)
            }
        }
        .padding(Tokens.Space.s4)
        .task { await model.start() }
        .accessibilityIdentifier("behaviour.compose")
    }

    // MARK: Step 1

    @ViewBuilder private var content: some View {
        legend(l10n.t("behaviour-compose-kind"))
        MbChipFlowLayout(spacing: Tokens.Space.s2, lineSpacing: Tokens.Space.s2) {
            ForEach(model.kindChoices, id: \.kind) { choice in
                choiceChip(choice.label, icon: BehaviourWords.icon(choice.kind), selected: model.kind == choice.kind,
                           warning: choice.kind == .incident) { model.choose(choice.kind) }
                    .accessibilityIdentifier("behaviour.compose.kind.\(choice.kind.rawValue)")
            }
        }
        if model.triedNext && model.kind == nil { MbFieldMessage(text: l10n.t("behaviour-error-kind"), isError: true) }
        if model.kind != nil {
            legend(model.motives.isEmpty
                ? l10n.t("behaviour-compose-motives") : digits.format(l10n.t("behaviour-compose-motives-count", model.motives.count)))
            MbChipFlowLayout(spacing: Tokens.Space.s2, lineSpacing: Tokens.Space.s2) {
                ForEach(model.motiveChoices, id: \.key) { motive in
                    choiceChip(motive.label, icon: model.motives.contains(motive.key) ? "check" : nil,
                               selected: model.motives.contains(motive.key), warning: false) { model.toggle(motive.key) }
                        .accessibilityIdentifier("behaviour.compose.motive.\(motive.key)")
                }
            }
            if model.triedNext && model.motivesMissing {
                MbFieldMessage(text: l10n.t("behaviour-error-motives"), isError: true)
            }
        }
        MbTextArea(
            label: l10n.t(model.needsText ? "behaviour-compose-text-required" : "behaviour-compose-text"),
            text: Binding(get: { model.text }, set: { model.text = $0 }), maxChars: BehaviourComposeModel.maxText,
            help: hints, error: model.triedNext && model.textInvalid ? l10n.t("behaviour-error-body") : nil,
            required: model.needsText
        )
        .accessibilityIdentifier("behaviour.compose.text")
        MbButton(l10n.t("behaviour-compose-next"), size: .wide) { Task { await model.next() } }
            .accessibilityIdentifier("behaviour.compose.next")
    }

    private var hints: String {
        var lines = [l10n.t("behaviour-compose-hint-health"), l10n.t("behaviour-compose-hint-wording")]
        if model.studentIds.count > 1 { lines.insert(l10n.t("behaviour-compose-hint-others"), at: 1) }
        return lines.joined(separator: "\n")
    }

    // MARK: Step 2

    @ViewBuilder private func audienceStep(_ compose: BehaviourWire.Compose) -> some View {
        MbRadioGroup(
            legend: l10n.t("behaviour-compose-audience"),
            options: BehaviourWire.Audience.allCases.map { MbOption(id: $0.rawValue, label: BehaviourWords.audience($0, l10n)) },
            selectedId: model.audience?.rawValue, enabled: !model.sending
        ) { id in
            if let audience = BehaviourWire.Audience(rawValue: id) { Task { await model.choose(audience) } }
        }
        .accessibilityIdentifier("behaviour.compose.audience")
        if model.triedSend && model.audience == nil {
            MbFieldMessage(text: l10n.t("behaviour-compose-audience-required"), isError: true)
        }
        if model.reachesFamily {
            // The count is the first pupil's; a selection shows each child's copy below.
            if model.studentIds.count == 1 {
                if compose.guardianRecipients == 0 {
                    MbBanner(kind: .warning, text: l10n.t("behaviour-compose-no-recipient"))
                } else {
                    Text(verbatim: digits.format(l10n.t("behaviour-compose-recipients", compose.guardianRecipients)))
                        .mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                }
            }
            if !model.previews.isEmpty {
                legend(l10n.t("behaviour-compose-preview"))
                if model.previews.count > 1 {
                    MbSegmented(
                        options: model.previews.indices.map { MbOption(id: String($0), label: model.previews[$0].studentName) },
                        selectedId: String(model.previewIndex)
                    ) { model.previewIndex = Int($0) ?? 0 }
                }
                FamilyCopyCard(copy: model.previews[min(model.previewIndex, model.previews.count - 1)])
                    .accessibilityIdentifier("behaviour.compose.preview")
            }
            Text(verbatim: l10n.t("behaviour-compose-push-line", schoolName)).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
        }
        if let failure = model.failure {
            MbBanner(kind: .error, text: l10n.t("behaviour-compose-refused", BehaviourWords.failure(failure, l10n)))
        }
        HStack(spacing: Tokens.Space.s2) {
            MbButton(l10n.t("behaviour-compose-back"), variant: .secondary, size: .wide, enabled: !model.sending) { model.back() }
            MbButton(l10n.t("behaviour-compose-send"), icon: "send", size: .wide, loading: model.sending) {
                Task { if let outcome = await model.send(), model.failure == nil { onDone(outcome) } }
            }
            .accessibilityIdentifier("behaviour.compose.send")
        }
    }

    // MARK: Pieces

    private func legend(_ text: String) -> some View {
        Text(verbatim: text).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg).accessibilityAddTraits(.isHeader)
    }

    /// A choice as a chip: the school tint when chosen («حادثة» the warning tint), the word always shown.
    private func choiceChip(_ label: String, icon: String?, selected: Bool, warning: Bool, action: @escaping () -> Void) -> some View {
        let colors = theme.colors
        let tint = warning ? colors.late : colors.main
        let shape = RoundedRectangle(cornerRadius: theme.radius.control)
        return Button(action: action) {
            HStack(spacing: 5) {
                if let icon { MbIconImage(name: icon, size: 16, color: selected ? tint : colors.fg2) }
                Text(verbatim: label).mbText(theme.type.small).fontWeight(selected ? .semibold : .regular).foregroundStyle(colors.fg)
            }
            .padding(.horizontal, 12)
            .frame(minHeight: Tokens.Size.touchTarget)
            .background(selected ? tint.opacity(0.14) : colors.raised, in: shape)
            .overlay(shape.strokeBorder(selected ? tint : colors.neutrals.lineStrong, lineWidth: selected ? 1.5 : Tokens.Size.hair))
            .contentShape(shape)
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(selected ? [.isButton, .isSelected] : .isButton)
    }
}
