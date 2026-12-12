import Foundation
import Home012

/// The school's own search (012 FR-053, `GET /search`): one call, at most five hits per kind, the same access as the
/// web rail. Teachers and employees both read as staff. A failure fails the search, so a person never reads a partial
/// list as complete.
struct LiveSearchService: GlobalSearchService {
    let api: API
    let membershipId: String

    func search(_ query: String) async throws -> SearchResults {
        let (client, id) = (api.home, membershipId)
        let wire = try await API.run { try await client.searchPeople(path: .init(membershipId: id), query: .init(q: query)).ok.body.json }
        var results = SearchResults()
        for group in wire.groups {
            let hits = group.items.prefix(SearchRules.perGroup).map { item in
                SearchHit(
                    kind: group.kind == .students ? .student : group.kind == .guardians ? .guardian : .staff,
                    id: item.id, title: item.nameAr ?? item.nameLatin ?? "", detail: item.detailKind == .none ? nil : item.detail
                )
            }
            switch group.kind {
            case .students: results.students = Array(hits)
            case .guardians: results.guardians = Array(hits)
            case .teachers, .employees: results.staff += hits
            }
        }
        return results
    }
}
