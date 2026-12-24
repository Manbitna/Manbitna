import Activities047
import Foundation

typealias ActWire = Activities047.Components.Schemas

/// 047 on the phone (US1, US3): the direction prepares, publishes, records answers and prints.
/// Office only; the school checks every write again.
protocol ActivitiesService: Sendable {
    func list(_ query: [String: String]) async throws(APIError) -> MbDataPage<ActWire.ActivitySummary>
    func printList(_ state: MbDataViewState) async throws(APIError) -> Data
    func options() async throws(APIError) -> ActWire.ActivityOptions
    func activity(_ id: String) async throws(APIError) -> ActWire.Activity
    func create(_ input: ActWire.ActivityInput) async throws(APIError) -> ActWire.Activity
    func update(_ id: String, _ input: ActWire.ActivityInput) async throws(APIError) -> ActWire.Activity
    func publish(_ id: String) async throws(APIError)
    func discard(_ id: String) async throws(APIError)
    func record(_ id: String, _ answer: ActWire.AnswerInput) async throws(APIError)
    func printActivity(_ id: String, invited: Bool, phones: Bool) async throws(APIError) -> Data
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
}

/// The first field message of a refusal, else its own words.
func activityFailure(_ error: APIError, _ l10n: L10n) -> String {
    if case .problem(let problem) = error, let first = problem.errors?.values.first { return first }
    return error.userMessage(l10n)
}
