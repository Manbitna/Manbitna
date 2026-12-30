import Testing
@testable import Manbitna

/// 057 FR-010 to FR-012: the summary first, then the whole choice in calls of the server's size, nobody twice. The
/// same cases as Android `BulkInviteTest`.
@MainActor
struct BulkInviteTests {
    actor School: BulkInviteService {
        private(set) var calls: [(whom: InviteMany, preview: Bool)] = []
        private var answers: [InviteManyResult]
        private let failOn: Int?

        init(_ answers: [InviteManyResult] = [], failOn: Int? = nil) { (self.answers, self.failOn) = (answers, failOn) }

        func inviteMany(_ whom: InviteMany, preview: Bool) async throws(APIError) -> InviteManyResult {
            calls.append((whom, preview))
            if preview { return InviteManyResult(invited: 70, queued: 5, noEmail: 2) }
            if calls.count == failOn { throw .transport(.offline) }
            return answers.removeFirst()
        }
    }

    @Test func nothingIsSentBeforeTheSummaryIsConfirmed() async {
        let school = School()
        let bulk = BulkInvite(service: school) { .students(["s-1", "s-2"]) }
        await bulk.preview()
        #expect(bulk.toSend == 75 && !bulk.started)
        let calls = await school.calls
        #expect(calls.count == 1 && calls[0].preview && calls[0].whom == .students(["s-1", "s-2"]))
    }

    @Test func theRestIsSentAsPersonsAndTheCountsAddUp() async {
        let school = School(
            [InviteManyResult(invited: 50, noEmail: 2, remaining: ["p-51", "p-75"]), InviteManyResult(invited: 20, queued: 5, unverified: 1)],
            failOn: 3
        )
        let bulk = BulkInvite(service: school) { .students(["s-1"]) }
        await bulk.preview()
        await bulk.send()
        #expect(bulk.failure != nil && !bulk.done)
        #expect(bulk.left == 25, "what was done stays counted")
        await bulk.send()
        #expect(bulk.done)
        #expect(await school.calls.last?.whom == .persons(["p-51", "p-75"]))
        #expect(bulk.sent == InviteManyResult(invited: 70, queued: 5, noEmail: 2, unverified: 1))
        let before = await school.calls.count
        await bulk.send()
        #expect(await school.calls.count == before)
    }
}
