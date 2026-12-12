import Foundation

/// Composes the existing directory reads: students and guardians (002), staff (003). A group the role may not
/// read is skipped before the call (`SchoolAccess` hides it; the school decides again on every read). One group
/// failing fails the search, so a person never reads a partial list as complete.
struct LiveSearchService: GlobalSearchService {
    let students: StudentsService
    let scheduling: any StaffService
    let access: SchoolAccess
    let studentLine: @Sendable (StudentSchemas.StudentSummary) -> String?

    func search(_ query: String) async throws -> SearchResults {
        var results = SearchResults()
        let limit = SearchRules.perGroup
        if access.allows(.Students) {
            let page = try await students.listStudents(
                query: query, statuses: [], attention: nil, cursor: nil, limit: limit
            )
            results.students = page.items.prefix(limit).map {
                SearchHit(kind: .student, id: $0.studentId, title: $0.displayName, detail: studentLine($0))
            }
        }
        if access.allows(.Guardians) {
            let page = try await students.listGuardians(query: query, cursor: nil)
            results.guardians = page.items.prefix(limit).map {
                SearchHit(kind: .guardian, id: $0.guardianId, title: $0.displayName, detail: nil)
            }
        }
        if access.allows(.Staff) {
            let members = try await scheduling.listStaff(query: query, kind: nil, directory: nil)
            results.staff = members.prefix(limit).map {
                SearchHit(kind: .staff, id: $0.id, title: $0.name, detail: $0.title)
            }
        }
        return results
    }
}
