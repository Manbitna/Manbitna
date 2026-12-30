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
                paper: context.app.access?.allows(.Paper) == true
                    ? context.app.context.map { LiveQueueSource(api: context.app.api, membershipId: $0.membershipId) } : nil,
                onSheet: { context.open(SchoolRoute(.Paper, prefill: ["open": $0])) },
                onRegisters: { context.open(SchoolRoute(context.app.access?.office == true ? .Today : .Registers)) }
            )
        }
    }
}
