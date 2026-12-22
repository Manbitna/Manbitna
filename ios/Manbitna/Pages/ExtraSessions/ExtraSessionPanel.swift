import SwiftUI

/// The extra session's part of its dated page (039 FR-025, FR-026, FR-035): its facts and history, and «تعديل»
/// and «إلغاء الحصة» while it may still change. Shows nothing for an ordinary class or one the person may not
/// read (the school answers 404).
struct ExtraSessionPanel: View {
    let context: PageContext
    let sessionId: String

    @State private var detail: Extra.Detail?
    @State private var cancelling = false
    @State private var failure: APIError?
    @State private var cancelled = false

    @Environment(\.l10n) private var l10n

    private var service: LiveExtraSessionsService? {
        context.app.context.map { LiveExtraSessionsService(api: context.app.api, membershipId: $0.membershipId) }
    }

    var body: some View {
        PageFormatReader(monthNames: context.app.context?.school.monthNames) { format in
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                if cancelled { MbBanner(kind: .success, text: l10n.t("extra-cancelled-banner")) }
                FailureBanner(failure: failure) { failure = nil }
                if let detail {
                    ExtraDetailContent(detail: detail, format: format)
                    let s = detail.session
                    if s.editable && !s.cancelled && context.app.access?.allows(.ExtraSessionForm) == true {
                        HStack(spacing: Tokens.Space.s2) {
                            MbButton(l10n.t("extra-edit"), variant: .secondary, icon: "pencil") {
                                context.open(SchoolRoute(.ExtraSessionForm, id: s.id))
                            }
                            MbButton(l10n.t("extra-cancel-session"), variant: .danger) { cancelling = true }
                        }
                    }
                }
            }
        }
        .mbLoad { await load(); return failure == nil }
        .mbBottomSheet(isPresented: $cancelling, title: l10n.t("extra-cancel-title")) {
            ExtraCancelForm { reason in
                guard let service else { return false }
                do throws(APIError) {
                    let trimmed = reason.schedTrimmed
                    _ = try await service.cancel(id: sessionId, reason: trimmed.isEmpty ? nil : trimmed)
                    cancelling = false
                    cancelled = true
                    await load()
                    return true
                } catch {
                    failure = error
                    return false
                }
            } onKeep: { cancelling = false }
        }
    }

    private func load() async {
        guard let service else { return }
        detail = try? await service.detail(id: sessionId)
    }
}
