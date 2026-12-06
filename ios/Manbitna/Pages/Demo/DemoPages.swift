import SwiftUI

/// School pages DemoMailbox (US4, P12). The demo build only: elsewhere the page stays pending, and nothing
/// opens it.
@MainActor
enum DemoPages: PageArea {
    static func view(_ context: PageContext) -> AnyView? {
        #if DEMO
        guard context.route.page == .DemoMailbox, let school = context.app.context?.school else { return nil }
        return AnyView(DemoMailboxView(
            model: DemoMailboxModel(service: APIDemoService(api: context.app.api)),
            timezone: school.timezone,
            monthNames: school.monthNames
        ))
        #else
        return nil
        #endif
    }
}
