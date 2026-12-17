import Foundation
import Home012

/// The generated shapes of the 012 home summary. The server decides which blocks exist, their order, the
/// calm state and the filled action; the app draws them as given (012 FR-044 to FR-051, 017 FR-036).
typealias HomeWire = Home012.Components.Schemas

/// Where a home action leads: a screen both apps have, or (for a screen only the web has) its web path.
struct HomeAction: Equatable, Sendable {
    var route: SchoolRoute?
    var webPath: String

    init(_ target: HomeWire.Target) {
        webPath = target.webPath
        let id = target.id
        route = switch target.screen {
        case .coverDesk: SchoolRoute(.CoverDesk)
        case .outstandingRegisters: SchoolRoute(.Outstanding)
        case .students: SchoolRoute(.Students)
        case .guardians: SchoolRoute(.Guardians)
        // The inbox opens its own notice, its read-tracking list (who has not opened it) and its drafts.
        case .notice: SchoolRoute(.Inbox, id: id)
        case .noticeRecipients: SchoolRoute(.Inbox, id: id, relatedId: "status")
        case .inboxDrafts: SchoolRoute(.Inbox, relatedId: "drafts")
        case .staffDirectory: SchoolRoute(.Staff)
        case .officeToday: SchoolRoute(.Today)
        case .absentToday: SchoolRoute(.AbsentPupils)
        case .groups: SchoolRoute(.Groups)
        case .group: id.map { SchoolRoute(.GroupDetail, id: $0) }
        case .enrolStudent: SchoolRoute(.Enrol)
        case .tuitionFollowUp: SchoolRoute(.Tuition)
        case .payer: id.map { SchoolRoute(.TuitionPayer, id: $0) }
        case .student: id.map { SchoolRoute(.StudentRecord, id: $0) }
        case .guardian: id.map { SchoolRoute(.GuardianRecord, id: $0) }
        case .staffMember: id.map { SchoolRoute(.StaffDetail, id: $0) }
        }
    }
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
    /// The registers not yet sent, the same read as the missing-registers page.
    func outstanding() async throws(APIError) -> [OutstandingRegister]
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

    func outstanding() async throws(APIError) -> [OutstandingRegister] { try await office.outstanding() }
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

    func load() async {
        loading = true
        defer { loading = false }
        do throws(APIError) {
            let summary = try await service.summary()
            self.summary = summary
            // Only roles with a day to show (not the finance officer) may read these.
            if summary.timeline != nil { today = try await service.today() }
            if summary.attendance != nil {
                registers = try await service.registers()
                outstanding = try? await service.outstanding()
            }
            failure = nil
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

    /// Loads, then asks again every `refreshSeconds` until the surrounding task is cancelled.
    func keepFresh() async {
        while !Task.isCancelled {
            await load()
            try? await Task.sleep(for: .seconds(refreshSeconds))
        }
    }
}
