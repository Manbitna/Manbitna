import SwiftUI

/// School pages Registers, Register, Correction, PupilAttendance (US1).
@MainActor
enum RegisterPages: PageArea {
    static func view(_ context: PageContext) -> AnyView? {
        let route = context.route
        switch route.page {
        case .Registers:
            return AnyView(RegistersPage(context: context))
        case .Register:
            guard let id = route.id else { return nil }
            return AnyView(RegisterPage(context: context, sessionId: id).id(id))
        case .Correction:
            guard let id = route.id, let student = route.relatedId else { return nil }
            return AnyView(CorrectionPage(context: context, sessionId: id, studentId: student).id("\(id)/\(student)"))
        case .PupilAttendance:
            guard let id = route.id else { return nil }
            return AnyView(PupilAttendancePage(context: context, studentId: id).id(id))
        default:
            return nil
        }
    }
}
