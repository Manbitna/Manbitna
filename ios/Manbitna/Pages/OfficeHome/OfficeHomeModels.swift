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

/// The three reads of the office home.
protocol OfficeHomeService: Sendable {
    func summary() async throws(APIError) -> HomeWire.HomeSummary
    func remind(sessionId: String) async throws(APIError)
}

struct LiveOfficeHomeService: OfficeHomeService {
    let api: API
    let membershipId: String

    func summary() async throws(APIError) -> HomeWire.HomeSummary {
        let (client, id) = (api.home, membershipId)
        return try await API.run { try await client.getHomeSummary(path: .init(membershipId: id)).ok.body.json }
    }

    func remind(sessionId: String) async throws(APIError) {
        let (client, id) = (api.attendance, membershipId)
        _ = try await API.run {
            try await client.remindRegisterTeacher(path: .init(membershipId: id, sessionId: sessionId)).accepted
        }
    }
}

/// The office home's state: the last answer stays on screen while the next one loads (a failed refresh never
/// blanks it), and the school asks again every `refreshSeconds` while the page is visible (FR-047).
@MainActor @Observable
final class OfficeHomeModel {
    private(set) var summary: HomeWire.HomeSummary?
    private(set) var failure: APIError?
    private(set) var loading = false
    /// Sessions whose teacher was reminded in this visit; the button says so instead of asking twice.
    private(set) var reminded: Set<String> = []
    private(set) var remindFailure: APIError?

    private let service: any OfficeHomeService
    init(service: any OfficeHomeService) { self.service = service }

    var refreshSeconds: Int { summary?.refreshSeconds.rawValue ?? 300 }

    func load() async {
        loading = true
        defer { loading = false }
        do throws(APIError) {
            summary = try await service.summary()
            failure = nil
        } catch {
            if !Task.isCancelled { failure = error }
        }
    }

    /// Reminds the teacher of the oldest overdue register (004 FR-018). A second reminder in the same hour
    /// answers `rate_limited`; the register is then already reminded.
    func remind(_ sessionId: String) async {
        remindFailure = nil
        do throws(APIError) {
            try await service.remind(sessionId: sessionId)
            reminded.insert(sessionId)
        } catch {
            if case .problem(let problem) = error, problem.code == "rate_limited" {
                reminded.insert(sessionId)
            } else if !Task.isCancelled {
                remindFailure = error
            }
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
