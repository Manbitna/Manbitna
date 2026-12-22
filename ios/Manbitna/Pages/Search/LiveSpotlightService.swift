import Foundation
import Spotlight044

/// `GET /spotlight` (044): the same matching, ranking and access as the web palette.
struct LiveSpotlightService: SpotlightService {
    let api: API
    let membershipId: String

    func answer(_ step: SpotlightStep) async throws -> SpotlightAnswer {
        let (client, id) = (api.spotlight, membershipId)
        let wire = try await API.run {
            try await client.spotlight(
                path: .init(membershipId: id),
                query: .init(q: step.q, task: step.task, record: step.record, all: step.all ? true : nil)
            ).ok.body.json
        }
        let rows = wire.rows.map { row in
            SpotlightRow(
                id: row.id, title: row.title, subtitle: row.subtitle, icon: row.icon, best: row.best ?? false,
                record: row.record, needs: row.needs, task: row.task,
                target: row.target.map { SpotlightTarget(screen: $0.screen, id: $0.id, page: $0.query?.additionalProperties["page"]) }
            )
        }
        return SpotlightAnswer(rows: rows, total: wire.total, suggestion: wire.suggestion)
    }
}
