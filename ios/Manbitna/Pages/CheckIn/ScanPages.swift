import SwiftUI

/// The entrance scanner page (028 M05); the class scanner opens from its register.
@MainActor
enum ScanPages: PageArea {
    static func view(_ context: PageContext) -> AnyView? {
        guard context.route.page == .Scan else { return nil }
        return AnyView(EntranceScanPage(context: context))
    }
}

private struct EntranceScanPage: View {
    let context: PageContext
    @State private var model: CheckInModel?

    init(context: PageContext) {
        self.context = context
        _model = State(initialValue: context.app.context.map {
            CheckInModel(api: LiveCheckInAPI(api: context.app.api, membershipId: $0.membershipId), mode: .entrance)
        })
    }

    var body: some View {
        if let model {
            CheckInView(
                model: model, zone: context.app.context?.school.timezone,
                onSheet: ["director", "administrator"].contains(context.app.context?.role ?? "")
                    ? { context.open(SchoolRoute(.Paper, prefill: ["sheet": $0])) } : nil
            )
        }
    }
}
