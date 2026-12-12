import Foundation
import Observation

struct CheckInResult: Equatable, Sendable {
    let outcome: String
    let studentName: String?
}

protocol CheckInAPI: Sendable {
    func checkIn(scanId: String, membershipId: String, sessionId: String, code: String) async throws(APIError) -> CheckInResult
}

struct LiveCheckInAPI: CheckInAPI {
    let api: API

    func checkIn(scanId: String, membershipId: String, sessionId: String, code: String) async throws(APIError) -> CheckInResult {
        try await API.run {
            let body = try await api.attendance.checkIn(
                path: .init(membershipId: membershipId),
                body: .json(.init(scanId: scanId, code: code, sessionId: sessionId))
            ).ok.body.json
            return CheckInResult(outcome: body.outcome.rawValue, studentName: body.studentName)
        }
    }
}

enum CheckInState: Equatable {
    case ready, sending, unavailable
    case answered(CheckInResult)
    case failed(APIError)
}

@Observable @MainActor
final class CheckInModel {
    private(set) var state: CheckInState = .ready

    private let api: any CheckInAPI
    private let membershipId: String
    private let sessionId: String

    init(api: any CheckInAPI, membershipId: String, sessionId: String) {
        self.api = api
        self.membershipId = membershipId
        self.sessionId = sessionId
    }

    func unavailable() { state = .unavailable }

    func scanned(_ text: String) async {
        guard state != .sending else { return }
        state = .sending
        do throws(APIError) {
            let result = try await api.checkIn(
                scanId: UUID().uuidString, membershipId: membershipId, sessionId: sessionId, code: text
            )
            state = .answered(result)
        } catch {
            state = .failed(error)
        }
    }

    static func outcomeKey(_ outcome: String) -> String {
        let known = ["accepted", "already_recorded", "already_taken", "not_on_roster", "closed", "disabled"]
        return "check-in-outcome-" + (known.contains(outcome) ? outcome.replacingOccurrences(of: "_", with: "-") : "invalid")
    }
}
