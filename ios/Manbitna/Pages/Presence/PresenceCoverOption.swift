import Observation
import SwiftUI

/// The group request on the 004 cancel confirmation (FR-009 to FR-012; Android `CoverScreens`): ticked by
/// default, the counts, the pupils left out with why, an optional waiting place («مكتب الإدارة» when empty) and
/// the text guardians will read. Unticked, the cancellation is exactly 004's.
@Observable @MainActor
final class PresenceCoverOption {
    var askGuardians = true
    var waitingPlace = ""
    private(set) var preview: PresenceWire.GroupPreview?
    private(set) var failure: APIError?

    private let service: any PresenceService
    private let sessionId: String

    init(service: any PresenceService, sessionId: String) {
        self.service = service
        self.sessionId = sessionId
    }

    func load() async {
        do throws(APIError) {
            preview = try await service.groupPreview(sessionId: sessionId)
            failure = nil
        } catch {
            failure = error
        }
    }

    /// The member sent with the cancellation: always, so an untick is said, not guessed.
    var request: CoverCancelPresence {
        let place = waitingPlace.trimmingCharacters(in: .whitespacesAndNewlines)
        return CoverCancelPresence(askGuardians: askGuardians, waitingPlace: askGuardians && !place.isEmpty ? String(place.prefix(80)) : nil)
    }
}

struct PresenceCoverBlock: View {
    @Bindable var option: PresenceCoverOption

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            MbCheckbox(label: l10n.t("presence-app-group-ask"), isOn: $option.askGuardians)
                .accessibilityIdentifier("cover.presence.ask")
            if option.askGuardians {
                if let p = option.preview {
                    Text(verbatim: digits.format(l10n.t(
                        "presence-app-group-counts", String(p.pupilCount), String(p.recipientCount), String(p.withoutAppCount)
                    )))
                    .mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                    if !p.excluded.isEmpty {
                        Text(verbatim: l10n.t("presence-app-group-excluded")).mbText(theme.type.caption).foregroundStyle(theme.colors.fg)
                        ForEach(p.excluded, id: \.studentId) { e in
                            Text(verbatim: "\(e.name) · \(e.causeLabel)").mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                        }
                    }
                    MbTextField(label: l10n.t("presence-app-waiting-place"), text: $option.waitingPlace, help: l10n.t("presence-app-waiting-place-hint"))
                    MbDetails(rows: [MbDetailRow(label: l10n.t("presence-app-message-preview"), value: p.messagePreview)])
                } else if let failure = option.failure {
                    MbBanner(kind: .error, text: failure.userMessage(l10n))
                }
            }
        }
        .padding(Tokens.Space.s3)
        .mbCard()
        // Part of the cover decision form: no pull (028 FR-037).
        .mbLoad(owner: option, refreshable: false) { await option.load(); return option.failure == nil }
        .accessibilityIdentifier("cover.presence")
    }
}
