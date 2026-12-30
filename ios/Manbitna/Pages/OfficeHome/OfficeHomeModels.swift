import Foundation
import Home012

/// The generated shapes of the 012 home summary. The server decides which blocks exist, their order, the
/// calm state and the filled action; the app draws them as given (012 FR-044 to FR-051, 017 FR-036).
typealias HomeWire = Home012.Components.Schemas

/// Where a home action leads: a screen both apps have, or (for a screen only the web has) its web path.
struct HomeAction: Equatable, Sendable {
    var route: SchoolRoute?
    var webPath: String

    private static func view(_ target: HomeWire.Target) -> [String: String] {
        let query = target.query?.additionalProperties ?? [:]
        return (query["view"] ?? query["status"]).map { ["view": $0] } ?? [:]
    }

    /// The staff page with its add form open.
    static let newStaff = "new"

    init(_ target: HomeWire.Target) {
        webPath = target.webPath
        let id = target.id
        route = switch target.screen {
        case .coverDesk: SchoolRoute(.CoverDesk)
        case .outstandingRegisters: SchoolRoute(.Outstanding)
        // The home names the status, a link the view: both open that view of the list (002 FR-029).
        case .students: SchoolRoute(.Students, prefill: Self.view(target))
        case .guardians: SchoolRoute(.Guardians)
        // The inbox opens its own notice, its read-tracking list (who has not opened it) and its drafts.
        case .notice: SchoolRoute(.Inbox, id: id)
        case .noticeRecipients: SchoolRoute(.Inbox, id: id, relatedId: "status")
        case .inboxDrafts: SchoolRoute(.Inbox, relatedId: "drafts")
        case .staffDirectory: SchoolRoute(.Staff)
        case .officeToday: SchoolRoute(.Today)
        case .absentToday: SchoolRoute(.AbsentPupils, prefill: (target.query?.additionalProperties ?? [:]).filter { $0.key == "view" })
        case .groups: SchoolRoute(.Groups)
        case .group: id.map { SchoolRoute(.GroupDetail, id: $0) }
        case .enrolStudent: SchoolRoute(.Enrol)
        case .tuitionFollowUp: SchoolRoute(.Tuition)
        case .payer: id.map { SchoolRoute(.TuitionPayer, id: $0) }
        case .student: id.map { SchoolRoute(.StudentRecord, id: $0) }
        case .guardian: id.map { SchoolRoute(.GuardianRecord, id: $0) }
        // 008 FR-011: the steps of the setup checklist.
        case .schoolSettings: SchoolRoute(.Settings)
        case .academicYears: SchoolRoute(.Calendar, relatedId: "years")
        case .programmes: SchoolRoute(.Calendar, relatedId: "programmes")
        case .rooms: SchoolRoute(.Calendar, relatedId: "rooms")
        case .newStaff: SchoolRoute(.Staff, relatedId: Self.newStaff)
        case .timetables: SchoolRoute(.Timetables)
        case .staffMember: id.map { SchoolRoute(.StaffDetail, id: $0) }
        }
    }
}

/// The «يحتاج انتباهك» block (027 FR-028 to FR-033, 033 FR-020). The school sends the cards filtered for the
/// viewer and ordered; the app shows the first five and expands the rest in place, and adds nothing of its own.
enum AttentionBlock {
    static let collapsedCount = 5

    static func shown(_ cards: [HomeWire.AttentionCard], expanded: Bool) -> [HomeWire.AttentionCard] {
        expanded ? cards : Array(cards.prefix(collapsedCount))
    }

    /// «عرض الكل (n)» is offered only while cards are hidden; n is the total.
    static func hiddenCount(_ cards: [HomeWire.AttentionCard], expanded: Bool) -> Int? {
        !expanded && cards.count > collapsedCount ? cards.count : nil
    }

    /// An icon for a card type; an unknown type (or none registered yet) gets the generic bell.
    static func icon(kind: String) -> String { icons[kind] ?? "bell" }
    // 038 to 040 add their card types here.
    private static let icons: [String: String] = [
        "extra_sessions_unseen": "plus", "extra_session_needs_decision": "plus",
    ]
        .merging(PresenceCards.icons) { first, _ in first } // 038
        .merging(BehaviourCards.icons) { first, _ in first } // 040 behaviour notes

    /// Where a card's action goes: a key the features register (038 to 040). The foundation registers none, so
    /// every action is disabled until a feature adds its route.
    static func route(for action: HomeWire.AttentionAction, in routes: AttentionRoutes = .production) -> SchoolRoute? {
        routes.route(key: action.route, id: action.id)
    }
}

/// The small registry that turns a route key (from an attention card or a staff alert link) into a page of the
/// app. 038 to 040 add their keys to `production`; nothing is registered by the foundation.
// shortcut: page routes only; a `sheet` route needs a registered sheet when the first feature adds one.
struct AttentionRoutes: Sendable {
    var registered: [String: @Sendable (String?) -> SchoolRoute?]

    private static let extraSessionRoutes: [String: @Sendable (String?) -> SchoolRoute?] = [
        // 039 R13: both card kinds open the list; the decision card's id opens that session's sheet.
        // Without a session, the card counts the ones nobody reviewed: the list opens on them (039 FR-045).
        "extra_sessions": { SchoolRoute(.ExtraSessions, id: $0, relatedId: $0 == nil ? "unseen" : nil) },
        // 059: the id is the pupil.
        "pupil_absence": { id in id.map { SchoolRoute(.PupilAbsences, id: $0) } },
    ]

    static let production = AttentionRoutes(registered: extraSessionRoutes
        .merging(PresenceCards.routes) { first, _ in first } // 038
        .merging(BehaviourCards.routes) { first, _ in first } // 040 behaviour notes
    )

    func route(key: String, id: String?) -> SchoolRoute? { registered[key]?(id) }
}

/// Today's registers: how many are expected and how many are in (004 `getAttendanceToday`).
struct RegisterProgress: Equatable, Sendable {
    var submitted: Int
    var expected: Int
}

/// The reads of the office home: the summary, and what the summary lacks for the 028 layout (the sessions'
/// ids, the completed registers and the absentees), each from the operation that already serves it.
protocol OfficeHomeService: Sendable {
    func summary() async throws(APIError) -> HomeWire.HomeSummary
    func today() async throws(APIError) -> OfficeToday
    func registers() async throws(APIError) -> RegisterProgress
    func absentPupils() async throws(APIError) -> [AbsentPupil]
    /// The registers not yet sent on `day` and the six days before, as the summary's row and the menu count them.
    func outstanding(until day: String) async throws(APIError) -> [OutstandingRegister]
}

struct LiveOfficeHomeService: OfficeHomeService {
    let api: API
    let membershipId: String

    private var office: LiveOfficeService {
        LiveOfficeService(
            attendance: api.attendance, scheduling: api.scheduling,
            students: StudentsService(client: api.students, membershipId: membershipId), membershipId: membershipId
        )
    }

    func summary() async throws(APIError) -> HomeWire.HomeSummary {
        let (client, id) = (api.home, membershipId)
        return try await API.run { try await client.getHomeSummary(path: .init(membershipId: id)).ok.body.json }
    }

    func today() async throws(APIError) -> OfficeToday { try await office.today(date: nil) }

    func registers() async throws(APIError) -> RegisterProgress {
        let (client, id) = (api.attendance, membershipId)
        let view = try await API.run { try await client.getAttendanceToday(path: .init(membershipId: id)).ok.body.json }
        return RegisterProgress(submitted: view.registersSubmitted, expected: view.registersExpected)
    }

    func absentPupils() async throws(APIError) -> [AbsentPupil] { try await office.absentPupils() }

    func outstanding(until day: String) async throws(APIError) -> [OutstandingRegister] {
        try await office.outstanding(from: SchedDates.addingDays(-6, to: day), to: SchedDates.addingDays(1, to: day))
    }
}

/// The office home's state: the last answer stays on screen while the next one loads (a failed refresh never
/// blanks it), and the school asks again every `refreshSeconds` while the page is visible (FR-047).
@MainActor @Observable
final class OfficeHomeModel {
    private(set) var summary: HomeWire.HomeSummary?
    private(set) var today: OfficeToday?
    private(set) var registers: RegisterProgress?
    /// nil when unread or refused: the summary's own registers line then stays.
    private(set) var outstanding: [OutstandingRegister]?
    /// nil until the sheet's read answers, so it never shows "nobody" while loading.
    private(set) var absentees: [AbsentPupil]?
    private(set) var absenteesFailure: APIError?
    private(set) var failure: APIError?
    private(set) var loading = false

    private let service: any OfficeHomeService
    init(service: any OfficeHomeService) { self.service = service }

    var refreshSeconds: Int { summary?.refreshSeconds.rawValue ?? 300 }

    /// Sessions under way at the school's time of the summary, cancelled ones aside.
    var running: [OfficeSession] {
        guard let now = summary?.now else { return [] }
        return (today?.sessions ?? []).filter {
            $0.status != "cancelled" && String($0.startTime.prefix(5)) <= now && now < String($0.endTime.prefix(5))
        }
    }

    /// The next lessons to start today: those of the earliest later start.
    var next: [OfficeSession] {
        guard let now = summary?.now else { return [] }
        let later = (today?.sessions ?? []).filter { $0.status != "cancelled" && String($0.startTime.prefix(5)) > now }
        let first = later.map(\.startTime).min()
        return later.filter { $0.startTime == first }
    }

    /// When the last load that succeeded started, and the data revision it saw (028 FR-036).
    private(set) var fresh: (at: ContinuousClock.Instant, revision: Int)?

    func load() async {
        loading = true
        defer { loading = false }
        let started = (at: ContinuousClock.now, revision: DataRevision.current)
        do throws(APIError) {
            let summary = try await service.summary()
            self.summary = summary
            // Only roles with a day to show (not the finance officer) may read these.
            if summary.timeline != nil { today = try await service.today() }
            if summary.attendance != nil {
                registers = try await service.registers()
                outstanding = try? await service.outstanding(until: summary.date)
            }
            failure = nil
            if !Task.isCancelled { fresh = started }
        } catch {
            if !Task.isCancelled { failure = error }
        }
    }

    func loadAbsentees() async {
        absenteesFailure = nil
        do throws(APIError) {
            // A late arrival is not an absence.
            absentees = try await service.absentPupils().filter { $0.mark != "late" }
        } catch {
            if !Task.isCancelled { absenteesFailure = error }
        }
    }

    /// Loads, then asks again every `refreshSeconds` until the surrounding task is cancelled (012 FR-047). Coming
    /// back to Home within that time after no write of the app's own waits for the rest of it (028 FR-036).
    func keepFresh() async {
        while !Task.isCancelled {
            if let wait = freshFor() {
                try? await Task.sleep(for: wait)
                continue
            }
            await load()
            try? await Task.sleep(for: .seconds(refreshSeconds))
        }
    }

    /// How long the last load stays current, or nil when the next load is due now.
    func freshFor(now: ContinuousClock.Instant = .now, revision: Int = DataRevision.current) -> Duration? {
        guard let fresh, failure == nil, fresh.revision == revision else { return nil }
        let left = Duration.seconds(refreshSeconds) - fresh.at.duration(to: now)
        return left > .zero ? left : nil
    }
}

extension [OutstandingRegister] {
    /// When the last of these late registers' sessions ended; nil while one still runs (a daily register is late after
    /// the school's cutoff, not after its session) or when one is of another day.
    func endedAt(today: String?, now: String?) -> String? {
        guard let today, let now = now?.prefix(5), let last = map({ $0.endTime.prefix(5) }).max(), last <= now,
              allSatisfy({ $0.sessionDate == today }) else { return nil }
        return String(last)
    }
}
