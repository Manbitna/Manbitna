import Behaviour040
import Foundation
import OpenAPIRuntime
import SwiftUI

// 040 behaviour notes: the generated client, the words the app adds (kinds, states, events) and the routes the
// feature registers. The school words every kind and motive for the pupil; the app never words a preset.

typealias BehaviourWire = Behaviour040.Components.Schemas

/// The 040 operations for one membership. The school decides access on every call.
struct BehaviourService: Sendable {
    let client: Behaviour040.Client
    let membershipId: String

    init(api: API, membershipId: String) {
        client = api.behaviour
        self.membershipId = membershipId
    }

    private var m: String { membershipId }

    func compose(studentId: String) async throws(APIError) -> BehaviourWire.Compose {
        try await API.run { try await client.getBehaviourCompose(path: .init(membershipId: m, studentId: studentId)).ok.body.json }
    }

    func preview(_ notes: BehaviourWire.NewNotes) async throws(APIError) -> [BehaviourWire.FamilyCopy] {
        try await API.run { try await client.previewBehaviourNotes(path: .init(membershipId: m), body: .json(notes)).ok.body.json }
    }

    func send(_ notes: BehaviourWire.NewNotes) async throws(APIError) -> [BehaviourWire.Note] {
        try await API.run { try await client.sendBehaviourNotes(path: .init(membershipId: m), body: .json(notes)).created.body.json }
    }

    func list(_ filter: BehaviourFilter, cursor: String?) async throws(APIError) -> BehaviourWire.NotePage {
        try await API.run {
            try await client.listBehaviourNotes(
                path: .init(membershipId: m),
                query: .init(
                    unread: filter.unread ? true : nil, kind: filter.kind, followUp: filter.followUp ? true : nil,
                    cursor: cursor
                )
            ).ok.body.json
        }
    }

    func note(_ id: String) async throws(APIError) -> BehaviourWire.NoteDetail {
        try await API.run { try await client.getBehaviourNote(path: .init(membershipId: m, noteId: id)).ok.body.json }
    }

    func acknowledge(_ id: String) async throws(APIError) -> BehaviourWire.NoteDetail {
        try await API.run { try await client.acknowledgeBehaviourNote(path: .init(membershipId: m, noteId: id)).ok.body.json }
    }

    func forwardPreview(_ id: String) async throws(APIError) -> BehaviourWire.ForwardPreview {
        try await API.run { try await client.getBehaviourForwardPreview(path: .init(membershipId: m, noteId: id)).ok.body.json }
    }

    func forward(_ id: String, guardianIds: [String], word: String?, ack: Bool) async throws(APIError) -> BehaviourWire.NoteDetail {
        try await API.run {
            try await client.forwardBehaviourNote(
                path: .init(membershipId: m, noteId: id),
                body: .json(.init(guardianIds: guardianIds, directionWord: word, ackRequested: ack))
            ).ok.body.json
        }
    }

    /// `on` is a school-local `yyyy-MM-dd`; without it, `done` closes the follow-up as done and otherwise cancels it (FR-045).
    func followUp(_ id: String, on: String?, done: Bool = false) async throws(APIError) -> BehaviourWire.NoteDetail {
        try await API.run {
            try await client.setBehaviourFollowUp(path: .init(membershipId: m, noteId: id), body: .json(.init(on: on, done: done))).ok.body.json
        }
    }

    /// `callId` is fixed per call, so a retried outcome is recorded once.
    func contactOutcome(_ id: String, guardianId: String, outcome: String, callId: String) async throws(APIError) -> BehaviourWire.NoteDetail {
        try await API.run {
            guard let value = Operations.RecordBehaviourContactOutcome.Input.Body.JsonPayload.OutcomePayload(rawValue: outcome) else {
                throw APIError.transport(.unrecognized)
            }
            return try await client.recordBehaviourContactOutcome(
                path: .init(membershipId: m, noteId: id), body: .json(.init(id: callId, guardianId: guardianId, outcome: value))
            ).ok.body.json
        }
    }

    func correct(
        _ id: String, kind: BehaviourWire.Kind, motives: [String], text: String?, reason: String, expectedVersion: Int
    ) async throws(APIError) -> BehaviourWire.NoteDetail {
        try await API.run {
            try await client.correctBehaviourNote(
                path: .init(membershipId: m, noteId: id),
                body: .json(.init(kind: kind, motives: motives, text: text, reason: reason, expectedVersion: expectedVersion))
            ).ok.body.json
        }
    }

    func withdraw(_ id: String, reason: String) async throws(APIError) -> BehaviourWire.NoteDetail {
        try await API.run {
            try await client.withdrawBehaviourNote(path: .init(membershipId: m, noteId: id), body: .json(.init(reason: reason))).ok.body.json
        }
    }

    func staffMessages(_ id: String) async throws(APIError) -> [BehaviourWire.StaffMessage] {
        try await API.run { try await client.listBehaviourStaffMessages(path: .init(membershipId: m, noteId: id)).ok.body.json }
    }

    func sendStaffMessage(_ id: String, messageId: String, text: String) async throws(APIError) -> BehaviourWire.StaffMessage {
        try await API.run {
            try await client.sendBehaviourStaffMessage(
                path: .init(membershipId: m, noteId: id), body: .json(.init(id: messageId, text: text))
            ).created.body.json
        }
    }

    /// FR-002: the notes per pupil of one lesson that this person may read.
    func lessonCounts(sessionId: String) async throws(APIError) -> [String: Int] {
        try await API.run {
            let rows = try await client.listBehaviourLessonCounts(path: .init(membershipId: m, sessionId: sessionId)).ok.body.json
            return Dictionary(rows.map { ($0.studentId, $0.count) }, uniquingKeysWith: +)
        }
    }

    func timeline(studentId: String) async throws(APIError) -> BehaviourWire.StudentTimeline {
        try await API.run { try await client.listStudentBehaviourNotes(path: .init(membershipId: m, studentId: studentId)).ok.body.json }
    }

    /// FR-031a: the CSV of at most 200 notes, audited by the school with the director's purpose.
    func export(studentId: String?, kind: BehaviourWire.Kind?, purpose: String) async throws(APIError) -> Data {
        try await API.run {
            let body = try await client.exportBehaviourNotes(
                path: .init(membershipId: m), query: .init(studentId: studentId, kind: kind, purpose: purpose)
            ).ok.body.csv
            return try await Data(collecting: body, upTo: 4 * 1024 * 1024)
        }
    }

    /// The guardian's copy behind a 005 child-specific item (`itemId` is the item's notice id).
    func familyNote(itemId: String) async throws(APIError) -> BehaviourWire.FamilyCopy {
        try await API.run { try await client.getFamilyBehaviourNote(path: .init(membershipId: m, itemId: itemId)).ok.body.json }
    }
}

/// The feed's filters (FR-019): one at a time on the phone, as the web's chips.
struct BehaviourFilter: Equatable, Sendable {
    var unread = false
    var followUp = false
    var kind: BehaviourWire.Kind?
}

extension EnvironmentValues {
    /// The school's name as the person reads it, for the lock-screen line of a preview (FR-046).
    @Entry var schoolName = ""
}

// MARK: - Words

enum BehaviourWords {
    /// Each kind always shows its icon with its word (FR-005); «حادثة» alone takes the danger tint.
    static func icon(_ kind: BehaviourWire.Kind) -> String {
        switch kind {
        case .praise: "thumbs-up"
        case .concern: "circle-alert"
        case .incident: "triangle-alert"
        }
    }

    static func kind(_ kind: BehaviourWire.Kind, _ l10n: L10n) -> String { l10n.t("behaviour-kind-\(kind.rawValue)") }

    static func audience(_ audience: BehaviourWire.Audience, _ l10n: L10n) -> String {
        l10n.t("behaviour-audience-\(audience.rawValue)")
    }

    /// Gendered keys keep the selector as argument 1. A person whose sex the school does not know gets the Fluent
    /// default (male).
    static func gendered(_ key: String, _ value: String, gender: String?, _ l10n: L10n) -> String {
        let form = gender == "female" ? "female" : "male"
        return l10n.t("\(key)-\(form)", form, value)
    }

    /// «من المعلّمة …», or «من المديرة …» for a note its author wrote as director (FR-046).
    static func signedBy(_ name: String, role: String?, gender: String?, _ l10n: L10n) -> String {
        gendered(role == "director" ? "behaviour-family-from-director" : "behaviour-family-from", name, gender: gender, l10n)
    }

    /// Who withdrew the note, by role: the direction can withdraw a teacher's note (FR-046).
    static func withdrawn(role: String?, gender: String?, _ l10n: L10n) -> String {
        gendered(role == "director" ? "behaviour-family-withdrawn-director" : "behaviour-family-withdrawn", "", gender: gender, l10n)
    }

    /// `directorGender` words «اطّلعت المديرة»; a list without the event uses the default form.
    static func status(_ status: BehaviourWire.Note.StatusPayload, _ l10n: L10n, directorGender: String? = nil) -> String {
        switch status {
        case .sent: l10n.t("behaviour-state-sent")
        case .readByDirection: l10n.t("behaviour-state-read-direction")
        case .acknowledgedByDirection: gendered("behaviour-state-acknowledged-direction", "", gender: directorGender, l10n)
        case .forwarded: l10n.t("behaviour-state-forwarded")
        case .opened: l10n.t("behaviour-state-opened")
        case .acknowledged: l10n.t("behaviour-state-acknowledged")
        case .replied: l10n.t("behaviour-state-replied")
        case .corrected: l10n.t("behaviour-state-corrected")
        case .withdrawn: l10n.t("behaviour-state-withdrawn")
        }
    }

    /// One history line. The school words `detail` (the outcome, the reason, the date or the direction's word).
    static func event(_ event: BehaviourWire.Event, _ l10n: L10n) -> String {
        let detail = event.detail ?? ""
        switch event.kind {
        case .sent: return l10n.t("behaviour-event-written")
        case .directionRead: return l10n.t("behaviour-state-read-direction")
        case .directionAcknowledged: return l10n.t("behaviour-event-direction-acknowledged")
        case .forwarded: return l10n.t("behaviour-event-forwarded")
        case .opened: return l10n.t("behaviour-state-opened")
        case .acknowledged: return l10n.t("behaviour-state-acknowledged")
        case .replied: return l10n.t("behaviour-state-replied")
        case .corrected: return l10n.t("behaviour-event-corrected", detail)
        case .called: return l10n.t("behaviour-event-called", detail)
        case .followUpSet: return l10n.t("behaviour-event-follow-up-set", detail)
        case .followUpCleared: return l10n.t(event.followUpDone == true ? "behaviour-event-follow-up-done" : "behaviour-event-follow-up-cleared")
        case .withdrawn: return l10n.t("behaviour-event-withdrawn", detail)
        }
    }

    /// A refusal's own words: the school puts the field's message in `errors`; otherwise the usual message.
    static func failure(_ error: APIError, _ l10n: L10n) -> String {
        if case .problem(let p) = error, let text = p.errors?.values.sorted().first, !text.isEmpty { return text }
        return error.userMessage(l10n)
    }

    /// The moment of an instant in the school's zone, as the app writes it.
    @MainActor static func day(_ date: Date, zone: String?, monthNames: String?, l10n: L10n, digits: SchoolDigits) -> String {
        SchoolDates(
            language: l10n.language.rawValue, calendar: SchoolCalendar(monthNames: monthNames, zone: zone), digits: digits
        ).moment(date)
    }
}

/// The kind as chip: icon and word, never the icon alone. Selected states use the school tint; «حادثة» alone the
/// warning tint, never the attendance green or red (FR-037).
struct BehaviourKindChip: View {
    let kind: BehaviourWire.Kind
    var label: String?

    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme

    var body: some View {
        let colors = theme.colors
        let tint = kind == .incident ? colors.late : colors.mainText
        let word = label ?? BehaviourWords.kind(kind, l10n)
        HStack(spacing: 5) {
            MbIconImage(name: BehaviourWords.icon(kind), size: 15, color: tint)
            Text(verbatim: word).mbText(theme.type.small).fontWeight(.semibold).foregroundStyle(colors.fg).mbLineLimit(1)
        }
        .padding(.horizontal, 9).padding(.vertical, 3)
        .frame(minHeight: 28)
        .background(tint.opacity(0.12), in: RoundedRectangle(cornerRadius: theme.radius.control))
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(word)
        .accessibilityIdentifier("behaviour.kind.\(kind.rawValue)")
    }
}

// MARK: - «يحتاج انتباهك» (FR-044)

/// The two card types of FR-044 and the route key the school gives their action (`id` = the note).
enum BehaviourCards {
    static let icons: [String: String] = [
        "behaviour_incident": "triangle-alert",
        "behaviour_follow_up": "calendar",
    ]

    static let routes: [String: @Sendable (String?) -> SchoolRoute?] = [
        "behaviour_note": { id in id.map { SchoolRoute(.BehaviourNotes, id: $0) } },
    ]
}

// MARK: - Pages

/// School pages BehaviourNotes (the director's feed) and MyBehaviourNotes (a teacher's own notes); with an id, the
/// note's detail over the list.
@MainActor
enum BehaviourPages: PageArea {
    static func view(_ context: PageContext) -> AnyView? {
        switch context.route.page {
        case .BehaviourNotes, .MyBehaviourNotes:
            guard let membershipId = context.app.context?.membershipId else { return nil }
            let service = BehaviourService(api: context.app.api, membershipId: membershipId)
            let director = context.app.access?.role == "director"
            if let id = context.route.id {
                return AnyView(NoteDetailView(context: context, service: service, noteId: id, director: director))
            }
            // A teacher reaches the feed's page only with a note; without one she gets her own notes.
            return AnyView(director && context.route.page == .BehaviourNotes
                ? AnyView(FeedView(context: context, service: service))
                : AnyView(MyNotesView(context: context, service: service)))
        default:
            return nil
        }
    }
}
