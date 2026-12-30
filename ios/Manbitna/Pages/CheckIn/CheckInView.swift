import AVFoundation
import SwiftUI

/// A register's own scan screen header: the class, its date, time and room, and the late context (028 M05).
struct ScanClassInfo: Equatable {
    var group: String
    var dateLine: String
    var teacher: String?
    /// The class end time shown in the late sentence.
    var endTime: String
    var late: ScanLate
}

/// The card scanner (028 M05): at the entrance (no class given) or inside one register. The camera reads
/// codes one after another; a result shows under the frame without hiding the next card, several matching
/// registers pause capture for one choice, an unknown result waits to be checked, and a background,
/// a lost grant or a sign-in change stops the camera and clears what was shown.
struct CheckInView: View {
    let model: CheckInModel
    var info: ScanClassInfo?
    var zone: String?
    /// The register's own close; nil on a pushed page, which the navigation bar closes.
    var onBack: (() -> Void)?
    /// 061: the office's paper sheets, read by the same camera; nil when the person may not.
    var paper: (any QueueSource)?
    var onSheet: ((String) -> Void)?

    @State private var found: PaperSheetRow?
    @State private var unknownSheet = false
    /// At the entrance: the day's registers, the way on without a camera.
    var onRegisters: (() -> Void)?

    @State private var front = false
    @State private var switchable = false
    @State private var attempt = 0
    @Environment(\.openURL) private var openURL
    @Environment(\.scenePhase) private var scenePhase
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits
    @Environment(\.dynamicTypeSize) private var typeSize
    private var active: Bool { scenePhase == .active && model.capturing }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                header
                if model.state != .camera(.denied) { camera }
                if unknownSheet { MbBanner(kind: .error, text: l10n.t("paper-error-unknown")) }
                if let found { PaperFoundCard(sheet: found) { onSheet?(found.id) } }
                resultArea
                recentList
            }
            .padding(Tokens.Space.s4)
        }
        .background(theme.colors.bg)
        .navigationTitle(l10n.t(info == nil ? "scan-attendance" : "scan-class-title"))
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            if let onBack {
                ToolbarItem(placement: .topBarLeading) {
                    Button(action: onBack) { Label(l10n.t("action-back"), systemImage: "chevron.backward") }
                        .accessibilityIdentifier("check-in-back")
                }
            }
        }
        .mbBottomSheet(isPresented: choosing, title: l10n.t("scan-result-choose")) { choiceSheet }
        // The camera page: no pull (028 FR-037); the recent list is read once and again on return to the app.
        .mbLoad(owner: model, refreshable: false) { await model.loadRecent(); return model.recent != nil }
        .task { debugScan() }
        .onChange(of: scenePhase) { _, phase in
            // A protected result never stays on a screen the person left; the list is read again on return.
            guard phase == .active else { return model.clearProtected() }
            // Back from the phone's settings with the camera allowed.
            if model.state == .camera(.denied), AVCaptureDevice.authorizationStatus(for: .video) == .authorized { model.retryCamera() }
            Task { await model.loadRecent() }
        }
        .onChange(of: model.state) { _, state in announce(state) }
    }

    // MARK: Header

    @ViewBuilder private var header: some View {
        if let info {
            VStack(alignment: .leading, spacing: Tokens.Space.s1) {
                Text(verbatim: info.group).mbText(theme.type.heading).foregroundStyle(theme.colors.fg)
                Text(verbatim: info.dateLine).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                if let teacher = info.teacher {
                    Text(verbatim: teacher).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                }
            }
            .accessibilityElement(children: .combine)
            .accessibilityIdentifier("scan.class")
            switch info.late {
            case .none: EmptyView()
            case .afterClose:
                MbBanner(kind: .warning, text: l10n.t("scan-late", info.endTime)).accessibilityIdentifier("scan.late")
            case .noArrivalAlert:
                MbBanner(kind: .warning, text: l10n.t("scan-late-no-alert-manual")).accessibilityIdentifier("scan.late")
            }
        } else {
            // The bar already names the page (DESIGN.md «Say each thing once»).
            Text(verbatim: l10n.t("scan-entrance-auto")).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
        }
    }

    // MARK: Camera

    /// The dark frame the code goes in. Without a camera it says why; the register stays markable by hand.
    private var camera: some View {
        let shape = RoundedRectangle(cornerRadius: 16)
        return ZStack {
            Color.black.opacity(0.88)
            if case .camera = model.state {
                EmptyView()
            } else {
                CameraScanner(
                    active: active, front: front,
                    onCode: { code in
                        if let paper, isSheetCode(code) {
                            Task {
                                found = try? await PaperCalls(source: paper).resolve(code)
                                unknownSheet = found == nil
                            }
                        } else {
                            found = nil
                            unknownSheet = false
                            Task { await model.scanned(code) }
                        }
                    },
                    onProblem: { model.cameraProblem($0) },
                    onSwitchable: { switchable = $0 }
                )
                .id(attempt)
            }
            frame
        }
        .aspectRatio(typeSize.isAccessibilitySize ? 1 : 1.25, contentMode: .fit)
        .clipShape(shape)
        .overlay(alignment: .bottomLeading) {
            if switchable {
                MbIconButton(icon: "refresh-cw", label: l10n.t("scan-camera-switch")) { front.toggle() }
                    .padding(Tokens.Space.s2)
                    .accessibilityIdentifier("scan.switch")
            }
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text(verbatim: l10n.t(paper == nil ? "scan-frame-hint" : "paper-scan-hint")))
        .accessibilityIdentifier("scan.camera")
    }

    private var frame: some View {
        GeometryReader { proxy in
            let side = min(proxy.size.width, proxy.size.height) * 0.62
            ZStack {
                RoundedRectangle(cornerRadius: 18).stroke(theme.colors.second, lineWidth: 3).frame(width: side, height: side)
                MbIconImage(name: "camera", size: 44, color: Color.white.opacity(0.35))
                Rectangle().fill(theme.colors.present).frame(width: side, height: 1.5)
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }

    // MARK: Result

    @ViewBuilder private var resultArea: some View {
        switch model.state {
        case .ready:
            hint
        case .sending:
            hint
            MbSkeleton(rows: 1)
        case .answered(let outcome):
            resultCard(outcome)
        case .choosing:
            hint
        case .uncertain:
            MbBanner(
                kind: .warning, text: l10n.t("scan-pending"), actionLabel: l10n.t("scan-reconcile"),
                onAction: { Task { await model.retry() } }
            )
            .accessibilityIdentifier("scan.uncertain")
        case .stopped(let outcome):
            MbBanner(kind: .error, text: l10n.t(CheckInModel.outcomeKey(outcome.outcome))).accessibilityIdentifier("scan.stopped")
        case .failed(let error):
            MbBanner(kind: .error, text: error.userMessage(l10n))
        case .camera(let problem):
            MbBanner(
                kind: .warning, text: l10n.t(problem.key(entrance: info == nil)),
                actionLabel: problem == .failed ? l10n.t("scan-retry") : nil,
                onAction: { attempt += 1; model.retryCamera() }
            )
            .accessibilityIdentifier("scan.camera-problem")
            // Asking again shows nothing once refused: only the phone's settings can allow it (028 FR-010).
            if problem == .denied || onRegisters != nil || (info != nil && onBack != nil) {
                MbButtonRow {
                    if let onRegisters {
                        MbButton(l10n.t("scan-open-registers"), variant: .secondary, size: .wide, action: onRegisters)
                    } else if info != nil, let onBack {
                        MbButton(l10n.t("scan-manual-fallback"), variant: .secondary, size: .wide, action: onBack)
                    }
                    if problem == .denied {
                        MbButton(l10n.t("scan-open-settings"), size: .wide) {
                            if let url = URL(string: UIApplication.openSettingsURLString) { openURL(url) }
                        }
                    }
                }
            }
        }
    }

    private var hint: some View {
        Text(verbatim: l10n.t(paper == nil ? "scan-frame-hint" : "paper-scan-hint"))
            .mbText(theme.type.body).foregroundStyle(theme.colors.fg)
            .frame(maxWidth: .infinity, minHeight: 56)
            .padding(.horizontal, Tokens.Space.s4)
            .background(theme.colors.raised, in: RoundedRectangle(cornerRadius: theme.radius.card))
    }

    /// The pupil, the sentence and (for the entrance) where the mark went. Success carries its own icon,
    /// so the answer never rests on colour alone.
    private func resultCard(_ outcome: ScanOutcome) -> some View {
        let success = CheckInModel.isSuccess(outcome.outcome)
        let place = outcome.target.map { [$0.group, $0.room].compactMap { $0 }.joined(separator: " · ") }
        return MbListCard {
            HStack(alignment: .top, spacing: Tokens.Space.s3) {
                VStack(alignment: .leading, spacing: Tokens.Space.s1) {
                    if let name = outcome.studentName {
                        Text(verbatim: name).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                    }
                    if let place, !place.isEmpty {
                        Text(verbatim: place).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                MbStatusChip(
                    kind: success ? .present : .late,
                    label: l10n.t(CheckInModel.outcomeKey(outcome.outcome))
                )
            }
            .padding(Tokens.Space.s4)
        }
        .accessibilityElement(children: .combine)
        .accessibilityIdentifier("scan.result")
    }

    // MARK: Choice

    private var choosing: Binding<Bool> {
        Binding(
            get: { if case .choosing = model.state { true } else { false } },
            set: { if !$0 { model.cancelChoice() } }
        )
    }

    @ViewBuilder private var choiceSheet: some View {
        if case .choosing(let outcome, let stale) = model.state {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                if stale { MbBanner(kind: .warning, text: l10n.t("scan-result-stale")) }
                if let name = outcome.studentName {
                    Text(verbatim: name).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                }
                Text(verbatim: l10n.t("scan-choose-body")).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                MbListCard {
                    ForEach(outcome.choices) { choice in
                        MbListRow(
                            primary: choice.group,
                            secondary: [choice.teacher, choice.room, interval(choice.startsAt, choice.endsAt)]
                                .compactMap { $0 }.joined(separator: " · "),
                            showDivider: choice.id != outcome.choices.last?.id,
                            onTap: { Task { await model.choose(choice) } },
                            trailing: { MbChevron() }
                        )
                        .accessibilityIdentifier("scan.choice")
                    }
                }
                MbButton(l10n.t("scan-choice-dismiss"), variant: .secondary, size: .wide) { model.cancelChoice() }
                    .accessibilityIdentifier("scan.choice-dismiss")
            }
            .padding(Tokens.Space.s4)
        }
    }

    private func interval(_ start: String, _ end: String) -> String? {
        guard let from = registerClock(start, zone: zone, digits: digits), let to = registerClock(end, zone: zone, digits: digits) else { return nil }
        return timeRange(from, to)
    }

    // MARK: Recent

    /// Accepted scans of this context only: names, group and time, never the card (M05).
    @ViewBuilder private var recentList: some View {
        if let recent = model.recent {
            MbSectionHeader(text: l10n.t(info == nil ? "scan-recent-title" : "scan-recent-title-class"))
                .padding(.horizontal, -Tokens.Space.s4)
            if recent.items.isEmpty {
                Text(verbatim: l10n.t("scan-recent-empty")).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                    .accessibilityIdentifier("scan.recent-empty")
            } else {
                MbListCard {
                    ForEach(recent.items) { item in
                        MbListRow(
                            primary: item.studentName,
                            secondary: [item.group, registerClock(item.at, zone: zone, digits: digits)].compactMap { $0 }.joined(separator: " · "),
                            showDivider: item.id != recent.items.last?.id
                        )
                    }
                }
                .accessibilityIdentifier("scan.recent")
            }
        }
    }

    // MARK: Behaviour

    private func announce(_ state: CheckInState) {
        switch state {
        case .answered(let outcome): AccessibilityNotification.Announcement(l10n.t(CheckInModel.outcomeKey(outcome.outcome))).post()
        case .uncertain: AccessibilityNotification.Announcement(l10n.t("scan-pending")).post()
        default: break
        }
    }

    private func debugScan() {
        #if DEBUG
        // UI tests have no camera: they hand over the text a scan would read.
        if let text = ProcessInfo.processInfo.environment["MANBITNA_SCAN_TEXT"] { Task { await model.scanned(text) } }
        #endif
    }
}
