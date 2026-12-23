import SwiftUI

/// The extra session's part of its dated page (039 FR-025, FR-035): its facts and history, and «تعديل» while it may
/// still change; cancelling is the page's own action, as for any lesson (038 FR-052). Shows nothing for an ordinary class or one the person may not
/// read (the school answers 404).
struct ExtraSessionPanel: View {
    let context: PageContext
    let sessionId: String

    @State private var detail: Extra.Detail?

    @Environment(\.l10n) private var l10n

    private var service: LiveExtraSessionsService? {
        context.app.context.map { LiveExtraSessionsService(api: context.app.api, membershipId: $0.membershipId) }
    }

    var body: some View {
        PageFormatReader(monthNames: context.app.context?.school.monthNames) { format in
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                if let detail {
                    ExtraDetailContent(detail: detail, format: format)
                    let s = detail.session
                    if s.editable && !s.cancelled && context.app.access?.allows(.ExtraSessionForm) == true {
                        MbButton(l10n.t("extra-edit"), variant: .secondary, icon: "pencil") {
                            context.open(SchoolRoute(.ExtraSessionForm, id: s.id))
                        }
                    }
                }
            }
        }
        .mbLoad { await load() }
    }

    private func load() async {
        guard let service else { return }
        detail = try? await service.detail(id: sessionId)
    }
}
