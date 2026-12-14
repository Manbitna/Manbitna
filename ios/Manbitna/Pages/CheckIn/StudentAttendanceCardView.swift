import Attendance004
import SwiftUI
import UIKit

struct StudentAttendanceCardView: View {
    let api: API
    let membershipId: String

    @Environment(\.dismiss) private var dismiss
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @State private var card: Components.Schemas.AttendanceCard?
    @State private var failure: APIError?
    @State private var attempt = 0

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(spacing: Tokens.Space.s3) {
                    if let card {
                        Text(verbatim: card.schoolName).mbText(theme.type.body)
                        if let photo = card.photo, let bytes = Data(base64Encoded: photo), let portrait = UIImage(data: bytes) {
                            Image(uiImage: portrait)
                                .resizable().scaledToFill()
                                .frame(width: 56, height: 56)
                                .clipShape(Circle())
                                .accessibilityHidden(true)
                        }
                        Text(verbatim: card.studentName).mbText(theme.type.bodyStrong)
                        qr(card.qrRows)
                        Text(verbatim: l10n.t("attendance-card-show-hint"))
                            .mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                    } else if let failure {
                        let unavailable = if case .problem(let problem) = failure { problem.status == 404 } else { false }
                        MbBanner(
                            kind: .warning,
                            text: unavailable ? l10n.t("attendance-card-not-available") : failure.userMessage(l10n),
                            actionLabel: failure.isRetryable ? l10n.t("sync-retry") : nil,
                            onAction: failure.isRetryable ? { attempt += 1 } : nil
                        )
                    } else {
                        MbSkeleton(rows: 2)
                    }
                }
                .frame(maxWidth: .infinity)
                .padding(Tokens.Space.s4)
            }
            .background(theme.colors.bg)
            .navigationTitle(l10n.t("attendance-card-my"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(l10n.t("action-close")) { dismiss() }
                }
            }
        }
        .task(id: attempt) {
            failure = nil
            do throws(APIError) {
                card = try await Self.loadCard(api: api, membershipId: membershipId)
            } catch {
                if !Task.isCancelled { failure = error }
            }
        }
    }

    private nonisolated static func loadCard(api: API, membershipId: String) async throws(APIError) -> Components.Schemas.AttendanceCard {
        try await API.run {
            try await api.attendance.getMyAttendanceCard(path: .init(membershipId: membershipId)).ok.body.json
        }
    }

    private func qr(_ rows: [String]) -> some View {
        Canvas { context, size in
            let module = floor(size.width / CGFloat(rows.count + 8))
            let offset = floor((size.width - CGFloat(rows.count) * module) / 2)
            var path = Path()
            for (y, row) in rows.enumerated() {
                for (x, pixel) in row.enumerated() where pixel == "1" {
                    path.addRect(CGRect(
                        x: offset + CGFloat(x) * module, y: offset + CGFloat(y) * module,
                        width: module, height: module
                    ))
                }
            }
            context.fill(path, with: .color(.black), style: FillStyle(antialiased: false))
        }
        .aspectRatio(1, contentMode: .fit)
        .frame(maxWidth: 300)
        .background(.white)
        .accessibilityLabel(l10n.t("attendance-card-qr"))
    }
}
