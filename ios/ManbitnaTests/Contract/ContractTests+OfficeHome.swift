import Foundation
import Testing
import Demo010
@testable import Manbitna

/// 012 FR-052 (T-home): the home summary and the people search, against the demo school.
extension ContractTests {
    @Test func directorReadsTheHomeSummary() async throws {
        let director = try await ContractHarness.shared.demo(.director)
        let service = LiveOfficeHomeService(api: director.api, membershipId: director.membershipId)
        let summary = try await read("getHomeSummary") { try await service.summary() }
        #expect(summary.role == .director)
        #expect(summary.decisions != nil && summary.attendance != nil)
        #expect(summary.fees == nil || summary.fees!.outstanding >= 0)
        #expect(summary.quickActions.isEmpty == false)
    }

    @Test func financeOfficerHomeHasOnlyTheFeeBlocks() async throws {
        let finance = try await ContractHarness.shared.demo(.financeOfficer)
        let service = LiveOfficeHomeService(api: finance.api, membershipId: finance.membershipId)
        let summary = try await read("getHomeSummary") { try await service.summary() }
        #expect(summary.role == .financeOfficer)
        #expect(summary.fees != nil)
        #expect(summary.decisions == nil && summary.attendance == nil && summary.timeline == nil && summary.groups == nil)
        #expect(summary.lastNotice == nil && summary.quickActions.isEmpty)
    }

    @Test func teacherHasNoOfficeHome() async throws {
        let teacher = try await ContractHarness.shared.demo(.teacher)
        let service = LiveOfficeHomeService(api: teacher.api, membershipId: teacher.membershipId)
        do {
            _ = try await service.summary()
            Issue.record("a teacher read the office home")
        } catch {
            if case .problem(let problem) = error { #expect(problem.status == 403) } else { Issue.record("not a 403: \(error)") }
        }
    }
}
