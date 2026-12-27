import Activities047
import Foundation

typealias ActWire = Activities047.Components.Schemas

/// 047 on the phone (US1, US3): the direction prepares, publishes, records answers and prints.
/// Office calls, then the guardian's own (US2); the school checks every write again.
protocol ActivitiesService: Sendable {
    func list(_ query: [String: String]) async throws(APIError) -> MbDataPage<ActWire.ActivitySummary>
    func printList(_ state: MbDataViewState) async throws(APIError) -> Data
    func options() async throws(APIError) -> ActWire.ActivityOptions
    func activity(_ id: String) async throws(APIError) -> ActWire.Activity
    func create(_ input: ActWire.ActivityInput) async throws(APIError) -> ActWire.Activity
    func update(_ id: String, _ input: ActWire.ActivityInput) async throws(APIError) -> ActWire.Activity
    func publish(_ id: String) async throws(APIError)
    /// Cancels a published activity and tells everyone invited or asked (047 US6).
    func cancel(_ id: String, reason: String) async throws(APIError)
    func discard(_ id: String) async throws(APIError)
    func record(_ id: String, _ answer: ActWire.AnswerInput) async throws(APIError)
    func printActivity(_ id: String, invited: Bool, phones: Bool) async throws(APIError) -> Data
    /// Invites the families not invited yet; returns how many pupils it reached.
    func invite(_ id: String) async throws(APIError) -> Int
    /// Reminds the unanswered, or one pupil's family.
    func remind(_ id: String, studentId: String?) async throws(APIError) -> Int
    /// The guardian's invitations; `openOnly` keeps today and later (Home).
    func invitations(studentId: String?, openOnly: Bool) async throws(APIError) -> [ActWire.FamilyActivity]
    func answer(noticeId: String, _ answer: ActWire.FamilyAnswerInput) async throws(APIError) -> ActWire.FamilyActivity
    /// Asks the supervisors not asked yet; returns how many.
    func ask(_ id: String) async throws(APIError) -> Int
    /// Reading the next steps sends nothing; running them skips what is already done (FR-019).
    func nextSteps(_ id: String) async throws(APIError) -> ActWire.NextSteps
    func runNext(_ id: String, _ input: ActWire.NextStepsInput) async throws(APIError)
    func createGroup(_ id: String, kind: String) async throws(APIError)
    /// The direction's record of a supervisor's reply.
    func recordReply(_ id: String, _ reply: ActWire.SupervisorRecordInput) async throws(APIError)
    /// The person's own supervisions (047 US4).
    func supervisions() async throws(APIError) -> [ActWire.Supervision]
    func supervision(_ id: String) async throws(APIError) -> ActWire.Supervision
    func reply(_ id: String, _ reply: ActWire.SupervisorReplyInput) async throws(APIError) -> ActWire.Supervision
}

struct LiveActivitiesService: ActivitiesService {
    let client: Activities047.Client
    let membershipId: String

    func list(_ q: [String: String]) async throws(APIError) -> MbDataPage<ActWire.ActivitySummary> {
        let (client, id) = (client, membershipId)
        let page = try await API.run {
            try await client.listActivities(path: .init(membershipId: id), query: .init(view: q["view"], q: q["q"])).ok.body.json
        }
        return MbDataPage(items: page.items, nextCursor: nil, views: page.views.map { ($0.key, $0.count) }, total: page.total)
    }

    func printList(_ state: MbDataViewState) async throws(APIError) -> Data {
        let (client, id) = (client, membershipId)
        let body = ActWire.ListPrint(
            view: state.view, q: state.q.isEmpty ? nil : state.q, sort: state.sort,
            title: state.title.isEmpty ? nil : state.title,
            filters: .init(additionalProperties: state.filters), ids: Array(state.ids), all: state.all
        )
        return try await API.run {
            let pdf = try await client.printActivities(path: .init(membershipId: id), body: .json(body)).ok.body.pdf
            return try await Data(collecting: pdf, upTo: 16 << 20)
        }
    }

    func options() async throws(APIError) -> ActWire.ActivityOptions {
        let (client, id) = (client, membershipId)
        return try await API.run { try await client.getActivityOptions(path: .init(membershipId: id)).ok.body.json }
    }

    func activity(_ activityId: String) async throws(APIError) -> ActWire.Activity {
        let (client, id) = (client, membershipId)
        return try await API.run { try await client.getActivity(path: .init(membershipId: id, activityId: activityId)).ok.body.json }
    }

    func create(_ input: ActWire.ActivityInput) async throws(APIError) -> ActWire.Activity {
        let (client, id) = (client, membershipId)
        return try await API.run { try await client.createActivity(path: .init(membershipId: id), body: .json(input)).created.body.json }
    }

    func update(_ activityId: String, _ input: ActWire.ActivityInput) async throws(APIError) -> ActWire.Activity {
        let (client, id) = (client, membershipId)
        return try await API.run {
            try await client.updateActivity(path: .init(membershipId: id, activityId: activityId), body: .json(input)).ok.body.json
        }
    }

    func publish(_ activityId: String) async throws(APIError) {
        let (client, id) = (client, membershipId)
        try await API.run { _ = try await client.publishActivity(path: .init(membershipId: id, activityId: activityId)).ok }
    }

    func cancel(_ activityId: String, reason: String) async throws(APIError) {
        let (client, id) = (client, membershipId)
        try await API.run {
            _ = try await client.cancelActivity(path: .init(membershipId: id, activityId: activityId), body: .json(.init(reason: reason))).ok
        }
    }

    func discard(_ activityId: String) async throws(APIError) {
        let (client, id) = (client, membershipId)
        try await API.run { _ = try await client.discardActivity(path: .init(membershipId: id, activityId: activityId)).noContent }
    }

    func record(_ activityId: String, _ answer: ActWire.AnswerInput) async throws(APIError) {
        let (client, id) = (client, membershipId)
        try await API.run {
            _ = try await client.recordActivityAnswer(path: .init(membershipId: id, activityId: activityId), body: .json(answer)).ok
        }
    }

    func printActivity(_ activityId: String, invited: Bool, phones: Bool) async throws(APIError) -> Data {
        let (client, id) = (client, membershipId)
        let body = ActWire.ActivityPrint(scope: invited ? "invited" : "participants", phones: phones)
        return try await API.run {
            let pdf = try await client.printActivity(path: .init(membershipId: id, activityId: activityId), body: .json(body)).ok.body.pdf
            return try await Data(collecting: pdf, upTo: 16 << 20)
        }
    }

    func invite(_ activityId: String) async throws(APIError) -> Int {
        let (client, id) = (client, membershipId)
        return try await API.run {
            try await client.inviteActivityFamilies(path: .init(membershipId: id, activityId: activityId)).ok.body.json.sent ?? 0
        }
    }

    func remind(_ activityId: String, studentId: String?) async throws(APIError) -> Int {
        let (client, id) = (client, membershipId)
        return try await API.run {
            try await client.remindActivityFamilies(path: .init(membershipId: id, activityId: activityId), body: .json(.init(studentId: studentId)))
                .ok.body.json.sent ?? 0
        }
    }

    func invitations(studentId: String?, openOnly: Bool) async throws(APIError) -> [ActWire.FamilyActivity] {
        let (client, id) = (client, membershipId)
        return try await API.run {
            try await client.listFamilyActivities(path: .init(membershipId: id), query: .init(studentId: studentId, state: openOnly ? "open" : nil))
                .ok.body.json.items
        }
    }

    func answer(noticeId: String, _ answer: ActWire.FamilyAnswerInput) async throws(APIError) -> ActWire.FamilyActivity {
        let (client, id) = (client, membershipId)
        return try await API.run {
            try await client.answerFamilyActivity(path: .init(membershipId: id, noticeId: noticeId), body: .json(answer)).ok.body.json
        }
    }

    func nextSteps(_ activityId: String) async throws(APIError) -> ActWire.NextSteps {
        let (client, id) = (client, membershipId)
        return try await API.run { try await client.getActivityNextSteps(path: .init(membershipId: id, activityId: activityId)).ok.body.json }
    }

    func runNext(_ activityId: String, _ input: ActWire.NextStepsInput) async throws(APIError) {
        let (client, id) = (client, membershipId)
        try await API.run {
            _ = try await client.runActivityNextSteps(path: .init(membershipId: id, activityId: activityId), body: .json(input)).ok
        }
    }

    func createGroup(_ activityId: String, kind: String) async throws(APIError) {
        let (client, id) = (client, membershipId)
        try await API.run {
            _ = try await client.createActivityGroup(path: .init(membershipId: id, activityId: activityId), body: .json(.init(kind: kind))).ok
        }
    }

    func ask(_ activityId: String) async throws(APIError) -> Int {
        let (client, id) = (client, membershipId)
        return try await API.run {
            try await client.askActivitySupervisors(path: .init(membershipId: id, activityId: activityId)).ok.body.json.sent ?? 0
        }
    }

    func recordReply(_ activityId: String, _ reply: ActWire.SupervisorRecordInput) async throws(APIError) {
        let (client, id) = (client, membershipId)
        try await API.run {
            _ = try await client.recordSupervisorReply(path: .init(membershipId: id, activityId: activityId), body: .json(reply)).ok
        }
    }

    func supervisions() async throws(APIError) -> [ActWire.Supervision] {
        let (client, id) = (client, membershipId)
        return try await API.run { try await client.listSupervisions(path: .init(membershipId: id)).ok.body.json.items }
    }

    func supervision(_ activityId: String) async throws(APIError) -> ActWire.Supervision {
        let (client, id) = (client, membershipId)
        return try await API.run { try await client.getSupervision(path: .init(membershipId: id, activityId: activityId)).ok.body.json }
    }

    func reply(_ activityId: String, _ reply: ActWire.SupervisorReplyInput) async throws(APIError) -> ActWire.Supervision {
        let (client, id) = (client, membershipId)
        return try await API.run {
            try await client.replyAsSupervisor(path: .init(membershipId: id, activityId: activityId), body: .json(reply)).ok.body.json
        }
    }
}

/// The first field message of a refusal, else its own words.
func activityFailure(_ error: APIError, _ l10n: L10n) -> String {
    if case .problem(let problem) = error, let first = problem.errors?.values.first { return first }
    return error.userMessage(l10n)
}
