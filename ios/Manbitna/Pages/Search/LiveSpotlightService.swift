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
                query: .init(
                    q: step.q, task: step.task, record: step.record, all: step.all ? true : nil,
                    roles: .all, places: ._1, write: ._1, _as: step.acting
                )
            ).ok.body.json
        }
        return SpotlightAnswer(wire)
    }
}

extension SpotlightAnswer {
    init(_ wire: Spotlight044.Components.Schemas.Spotlight) {
        let rows = wire.rows.map { row in
            SpotlightRow(
                id: row.id, title: row.title, subtitle: row.subtitle, icon: row.icon, best: row.best ?? false,
                record: row.record, needs: row.needs, task: row.task,
                target: row.target.map {
                    SpotlightTarget(screen: $0.screen, id: $0.id, query: $0.query?.additionalProperties ?? [:])
                },
                subject: row.subject, membershipId: row.membershipId, roleLabel: row.roleLabel
            )
        }
        let parts = (wire.parts ?? []).map { part in
            SpotlightPart(
                kind: part.kind.rawValue, label: part.label, problem: part.problem, without: part.without,
                choices: part.choices.map { SpotlightPart.Choice(label: $0.label, q: $0.q) }
            )
        }
        self.init(rows: rows, total: wire.total, suggestion: wire.suggestion, parts: parts, validUntil: wire.validUntil)
    }
}
