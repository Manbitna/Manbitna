import SwiftUI

extension CheckInCode {
    /// The code to show at `serverNow`, or nil outside the scan window.
    static func at(_ key: RegisterCheckIn, session: String, serverNow: Date) -> String? {
        guard let opens = WireTime.date(key.windowOpensAt), let closes = WireTime.date(key.windowClosesAt),
              serverNow >= opens, serverNow < closes,
              let secret = Data(base64Encoded: key.phoneKey),
              let sessionId = UUID(uuidString: session), let teacher = UUID(uuidString: key.teacherMembershipId)
        else { return nil }
        return phone(key: secret, session: sessionId, teacher: teacher, unixSeconds: Int(serverNow.timeIntervalSince1970))
    }
}

/// The teacher's changing code (020 FR-001 to FR-004; Android `ShowCodeScreen`). It works offline once the
/// register is open.
struct ShowCodeView: View {
    let model: RegisterModel
    let register: RegisterSnapshot
    let onHide: () -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        VStack(spacing: 0) {
            MbHeaderBand {
                HStack(spacing: Tokens.Space.s3) {
                    MbBandButton(icon: "arrow-left", label: l10n.t("action-back"), action: onHide)
                    MbBandTitle(text: register.session.group.label)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                .padding(.top, Tokens.Space.s1)
            }
            ScrollView {
                VStack(spacing: Tokens.Space.s3) {
                    Text(verbatim: isolate(digits.format("\(register.session.startTime)–\(register.session.endTime)")))
                        .mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                    // Ticks fall on the school's step boundaries; the extra 50 ms keeps rounding on the right side.
                    TimelineView(.periodic(from: Date(timeIntervalSince1970: -model.clockOffset), by: Double(CheckInCode.stepSeconds))) { tick in
                        code(serverNow: tick.date.addingTimeInterval(model.clockOffset + 0.05))
                    }
                    let count = register.roster.filter { $0.source?.hasPrefix("check_in") == true }.count
                    Text(verbatim: l10n.t("check-in-count", count, isolate(digits.format(count))))
                        .mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                        .accessibilityIdentifier("show-code-count")
                    if model.checkInOffline { MbBanner(kind: .info, text: l10n.t("offline-banner")) }
                    MbButton(l10n.t("check-in-hide"), size: .wide, action: onHide)
                }
                .padding(Tokens.Space.s4)
            }
        }
        .background(theme.colors.bg)
        .task {
            while !Task.isCancelled {
                await model.refreshCheckIns()
                try? await Task.sleep(for: .seconds(CheckInCode.stepSeconds))
            }
        }
        // A screen that sleeps hides the code from the class.
        .onAppear { UIApplication.shared.isIdleTimerDisabled = true }
        .onDisappear { UIApplication.shared.isIdleTimerDisabled = false }
    }

    @ViewBuilder private func code(serverNow: Date) -> some View {
        if let key = register.checkIn,
           let text = CheckInCode.at(key, session: register.session.id, serverNow: serverNow),
           let image = CheckInCode.image(text) {
            // Black on white in both themes: scanners need the contrast, with a quiet zone around it.
            Image(decorative: image, scale: 1)
                .interpolation(.none)
                .resizable()
                .scaledToFit()
                .padding(Tokens.Space.s4)
                .background(Color.white)
                .accessibilityElement()
                .accessibilityLabel(Text(verbatim: l10n.t("check-in-hint")))
                .accessibilityIdentifier("show-code-qr")
            Text(verbatim: l10n.t("check-in-hint"))
                .mbText(theme.type.caption).foregroundStyle(theme.colors.fg2)
                .multilineTextAlignment(.center)
        } else {
            MbBanner(kind: .info, text: l10n.t("check-in-closed"))
        }
    }
}
