import SwiftUI

/// What every student, guardian and import screen needs: the shell's page context, this school's
/// 002 service, and the role's access. Nil when the school context is gone (the shell is leaving).
@MainActor
struct StudentPageContext {
    let page: PageContext
    let service: StudentsService
    let access: SchoolAccess
    let membershipId: String

    init?(_ page: PageContext) {
        guard let membershipId = page.app.context?.membershipId, let access = page.app.access else { return nil }
        self.page = page
        self.service = StudentsService.live(page.app, membershipId: membershipId)
        self.access = access
        self.membershipId = membershipId
    }

    /// The groups a pupil can be put in (FR-024).
    var groups: any GroupsService { LiveSchedulingService(api: page.app.api, membershipId: membershipId) }
    var app: AppModel { page.app }
    var route: SchoolRoute { page.route }

    func open(_ target: SchoolPage, id: String? = nil, prefill: [String: String] = [:]) { page.open(SchoolRoute(target, id: id, prefill: prefill)) }
    func back() { page.back() }

    /// A failed request reaches the app as well, so a `401` ends the session and a `403` re-checks the role.
    func report(_ failure: StudentFailure) {
        guard !failure.cancelled else { return }
        app.noteFailure(failure.api)
    }
}

/// School pages Students, StudentRecord, Enrol, EditStudent, Duplicates, Guardians, GuardianRecord, Import, ImportHistory (US3).
@MainActor
enum StudentPages: PageArea {
    static func view(_ context: PageContext) -> AnyView? {
        switch context.route.page {
        case .Students, .StudentRecord, .StudentProgress, .Recitation, .Enrol, .EditStudent, .Duplicates, .Guardians, .GuardianRecord, .Import, .ImportHistory:
            guard let page = StudentPageContext(context) else { return nil }
            return build(page)
        default:
            return nil
        }
    }

    private static func build(_ page: StudentPageContext) -> AnyView? {
        switch page.route.page {
        case .Students: AnyView(StudentDirectoryPage(page: page))
        case .StudentRecord: page.route.id.map { AnyView(StudentRecordPage(page: page, studentId: $0, initialTab: page.route.relatedId ?? "overview")) }
        case .StudentProgress: page.route.id.map { AnyView(StudentProgressPage(page: page, studentId: $0)) }
        case .Recitation: page.route.id.map { AnyView(RecitationPage(page: page, groupId: $0)) }
        case .Enrol: AnyView(EnrolStudentPage(page: page))
        case .EditStudent: page.route.id.map { AnyView(EditStudentPage(page: page, studentId: $0)) }
        case .Duplicates: AnyView(DuplicatesPage(page: page))
        case .Guardians: AnyView(GuardianListPage(page: page))
        case .GuardianRecord: page.route.id.map { AnyView(GuardianRecordPage(page: page, guardianId: $0)) }
        case .Import: AnyView(ImportWizardPage(page: page, resumeBatchId: page.route.id))
        case .ImportHistory: AnyView(ImportHistoryPage(page: page))
        default: nil
        }
    }
}
