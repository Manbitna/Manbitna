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
    @State private var readingSession = SheetReadingSession()
    @State private var steadiness = SteadinessTracker()
    @State private var layoutSpec: LayoutSpec? = LayoutSpec.loadBundled()
    @State private var resolvedSheet: PaperResolved?
    @State private var resolvedCode: String?
    @State private var stopCard: ReadingStopKind?
    @State private var liveHint: String?
    @State private var cornersNorm: [Point2D] = []
    @State private var duplicatePage: Int?
    @State private var readComplete = false
    @State private var reviewingPhoto = false
    @State private var rescanUnreadOnly = false
    @State private var resolving = false
    @State private var analyzing = false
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
        Group {
            if reviewingPhoto, let paper, let entry = resolvedSheet?.entry, let reading = readingSession.current {
                AttendancePhotoReviewView(
                    calls: PaperCalls(source: paper),
                    entry: entry,
                    reading: reading,
                    onUpdateReading: { readingSession.replace($0) },
                    onRescanUnread: {
                        rescanUnreadOnly = true
                        reviewingPhoto = false
                        readComplete = false
                        duplicatePage = nil
                        liveHint = nil
                        cornersNorm = []
                        steadiness.reset()
                    },
                    onSaved: { _ in resetReading() },
                    onBack: { resetReading() }
                )
            } else if reviewingPhoto, let paper, let memo = resolvedSheet?.memo, let reading = readingSession.current {
                MemoPhotoReviewView(
                    calls: PaperCalls(source: paper),
                    memo: memo,
                    reading: reading,
                    onUpdateReading: { readingSession.replace($0) },
                    onSaved: { resetReading() },
                    onBack: { resetReading() }
                )
            } else if reviewingPhoto, let paper, let extras = resolvedSheet?.extras, let reading = readingSession.current {
                ExtrasPhotoReviewView(
                    calls: PaperCalls(source: paper),
                    extras: extras,
                    reading: reading,
                    onUpdateReading: { readingSession.replace($0) },
                    onSaved: { resetReading() },
                    onBack: { resetReading() }
                )
            } else {
                scannerBody
            }
        }
        .onChange(of: scenePhase) { _, phase in
            // A protected result never stays on a screen the person left; the list is read again on return (FR-022).
            guard phase == .active else {
                resetReading()
                return model.clearProtected()
            }
            // Back from the phone's settings with the camera allowed.
            if model.state == .camera(.denied), AVCaptureDevice.authorizationStatus(for: .video) == .authorized { model.retryCamera() }
            Task { await model.loadRecent() }
        }
    }

    private var scannerBody: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                header
                if model.state != .camera(.denied) { camera }
                if unknownSheet { MbBanner(kind: .error, text: l10n.t("paper-error-unknown")) }
                sheetArea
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
            Text(verbatim: l10n.t(paper == nil ? "scan-entrance-auto" : "paper-photo-idle-hint"))
                .mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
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
                    active: active && stopCard == nil && !readComplete, front: front,
                    onCode: { code in
                        if let paper, isSheetCode(code) {
                            Task {
                                guard let res = try? await PaperCalls(source: paper).resolveFull(code, includeEntry: true) else {
                                    unknownSheet = true; found = nil; return
                                }
                                unknownSheet = false
                                resolvedCode = code
                                resolvedSheet = res
                                found = res.sheet
                                _ = handleResolvedStop(res)
                            }
                        } else {
                            resetReading()
                            Task { await model.scanned(code) }
                        }
                    },
                    onProblem: { model.cameraProblem($0) },
                    onSwitchable: { switchable = $0 },
                    onSheetFrame: (info == nil && paper != nil && layoutSpec != nil) ? { code, qrCorners, luma in
                        handleSheetFrame(code: code, qrCorners: qrCorners, frame: luma)
                    } : nil
                )
                .id(attempt)
            }
            if !cornersNorm.isEmpty { CornerDotsOverlay(cornersNormalized: cornersNorm) }
            if info != nil || paper == nil { frame }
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
        .accessibilityLabel(Text(verbatim: l10n.t(paper == nil ? "scan-frame-hint" : "paper-photo-idle-hint")))
        .accessibilityIdentifier("scan.camera")
    }

    @ViewBuilder private var sheetArea: some View {
        if let stopCard {
            ReadingStopCard(stop: stopCard)
        } else if info == nil, paper != nil, model.state == .camera(.denied) {
            ReadingStopCard(stop: .cameraDenied(
                onOpenSettings: { if let url = URL(string: UIApplication.openSettingsURLString) { openURL(url) } },
                onPaperSheets: { onRegisters?() }
            ))
        } else if let sheetMeta = resolvedSheet?.sheet ?? found, readComplete, let reading = readingSession.current {
            let entry = resolvedSheet?.entry
            let isMemo = resolvedSheet?.memo != nil || resolvedSheet?.extras != nil
            let dayAnswers: [AnswerReading] = isMemo
                ? reading.pages.values.flatMap(\.answers)
                : {
                    let initialDay = entry.map { ReadingRules.pickInitialDayIndex(sessions: $0.reviewSessions, reading: reading) } ?? 0
                    return reading.pages.values.flatMap(\.answers).filter { $0.day == initialDay }
                }()
            ReadingDoneOverlay(
                sheetName: sheetMeta.name,
                subtitle: "\(sheetMeta.teacher) · \(sheetMeta.when)",
                absent: isMemo ? 0 : dayAnswers.filter { $0.status == .clear && $0.proposedValue == "absent" }.count,
                late: isMemo ? 0 : dayAnswers.filter { $0.status == .clear && $0.proposedValue == "late" }.count,
                excused: isMemo ? 0 : dayAnswers.filter { $0.status == .clear && $0.proposedValue == "excused" }.count,
                present: isMemo
                    ? dayAnswers.filter { $0.status == .clear && !($0.proposedValue ?? "").isEmpty }.count
                    : dayAnswers.filter { $0.status == .clear && $0.proposedValue == "present" }.count,
                toConfirm: dayAnswers.filter { $0.status != .clear }.count,
                onAnother: { resetReading() },
                onReview: {
                    if entry != nil || isMemo { reviewingPhoto = true }
                    else { let id = sheetMeta.id; resetReading(); onSheet?(id) }
                }
            )
        } else if let sheetMeta = resolvedSheet?.sheet ?? found {
            PaperFoundCard(sheet: sheetMeta) { let id = sheetMeta.id; resetReading(); onSheet?(id) }
            Text(verbatim: l10n.t("paper-photo-private-note")).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
            MbButton(l10n.t("paper-photo-manual-entry"), variant: .secondary, icon: "pencil", size: .wide) {
                let id = sheetMeta.id; resetReading(); onSheet?(id)
            }
        }
        if let reading = readingSession.current, reading.totalPages > 1 {
            MultiPageStrip(
                totalPages: reading.totalPages,
                readPages: Set(reading.pages.keys),
                pageSize: resolvedSheet?.entry?.page_size ?? 20,
                duplicatePage: duplicatePage
            ) { _ in
                let id = reading.sheetId; resetReading(); onSheet?(id)
            }
        }
    }

    private func resetReading() {
        readingSession.clear()
        steadiness.reset()
        resolvedSheet = nil
        resolvedCode = nil
        found = nil
        unknownSheet = false
        stopCard = nil
        liveHint = nil
        cornersNorm = []
        duplicatePage = nil
        readComplete = false
        reviewingPhoto = false
        rescanUnreadOnly = false
    }

    @discardableResult private func handleResolvedStop(_ res: PaperResolved) -> Bool {
        if let form = res.form {
            stopCard = .handwrittenForm(
                isSlip: form.kind == "behaviour_slip",
                teacher: form.teacher ?? "",
                onOpenForm: { if let id = form.staff_id { resetReading(); onSheet?(id) } else { resetReading() } },
                onClose: { resetReading() }
            )
            return true
        }
        guard let sheet = res.sheet else { return false }
        if sheet.state == "replaced" {
            let nextId = sheet.replaced_by ?? sheet.id
            stopCard = .replaced(
                newNumber: sheet.replaced_by_number ?? sheet.number,
                date: sheet.replaced_on ?? "",
                onOpenReplacement: { resetReading(); onSheet?(nextId) },
                onClose: { resetReading() }
            )
            return true
        }
        if (sheet.layout ?? 1) > SUPPORTED_MAX_LAYOUT {
            stopCard = .newerLayout(onUpdate: {}, onManual: { let id = sheet.id; resetReading(); onSheet?(id) })
            return true
        }
        return false
    }

    private func handleSheetFrame(code: String, qrCorners: [Point2D], frame: LumaFrame) {
        guard let paper, let spec = layoutSpec, !resolving, !analyzing, stopCard == nil, !readComplete else { return }
        if resolvedCode != code {
            resolving = true
            Task {
                defer { resolving = false }
                guard let res = try? await PaperCalls(source: paper).resolveFull(code, includeEntry: true) else {
                    unknownSheet = true; return
                }
                unknownSheet = false
                resolvedCode = code
                resolvedSheet = res
                found = res.sheet
                if handleResolvedStop(res) { return }
                if let s = res.sheet {
                    readingSession.start(
                        sheetId: s.id, number: s.number, kind: s.kind ?? "attendance",
                        layout: s.layout ?? 1, totalPages: s.pages ?? 1, nowMs: Int64(Date().timeIntervalSince1970 * 1000)
                    )
                }
            }
            return
        }
        guard let res = resolvedSheet, let s = res.sheet else { return }
        let kind = s.kind ?? "attendance"
        let pageNo = res.page ?? 1
        if !rescanUnreadOnly, readingSession.current?.pages[pageNo] != nil {
            duplicatePage = pageNo
            return
        }
        let started = ProcessInfo.processInfo.systemUptime
        let outcome: ReadOutcome
        if kind == "attendance", let entry = res.entry {
            duplicatePage = nil
            analyzing = true
            let pageSize = entry.page_size ?? 20
            let pageOffset = (pageNo - 1) * pageSize
            let totalPrinted = (entry.printed_students?.isEmpty == false) ? entry.printed_students!.count : entry.students.count
            let pagePupils = max(1, min(pageSize, totalPrinted - pageOffset))
            outcome = SheetReader.readAttendance(
                frame: frame, qrCorners: qrCorners, spec: spec,
                dayCount: max(1, min(7, entry.sessions.count)),
                pupilCount: pagePupils,
                pageNumber: pageNo,
                printedStudents: entry.printed_students ?? [],
                sessionIds: entry.sessions.map(\.id)
            )
        } else if (kind == "recitation" || kind == "start"), let memo = res.memo {
            duplicatePage = nil
            analyzing = true
            let pageSize = memo.page_size ?? (kind == "start" ? 20 : 12)
            let pageOffset = (pageNo - 1) * pageSize
            let totalPrinted = (memo.printed_students?.isEmpty == false) ? memo.printed_students!.count : memo.students.count
            let pagePupils = max(1, min(pageSize, totalPrinted - pageOffset))
            let printed = (memo.printed_students?.isEmpty == false) ? memo.printed_students! : memo.students.map(\.id)
            outcome = kind == "start"
                ? SheetReader.readStart(frame: frame, qrCorners: qrCorners, spec: spec, pupilCount: pagePupils, pageNumber: pageNo, printedStudents: printed)
                : SheetReader.readRecitation(frame: frame, qrCorners: qrCorners, spec: spec, pupilCount: pagePupils, pageNumber: pageNo, printedStudents: printed)
        } else if (kind == "exercises" || kind == "term" || kind == "availability"), let extras = res.extras {
            duplicatePage = nil
            analyzing = true
            let printed = (extras.students ?? []).map(\.id)
            let pageSize = kind == "exercises" ? 12 : 6
            let pageOffset = (pageNo - 1) * pageSize
            let pagePupils = max(1, min(pageSize, printed.count - pageOffset))
            if kind == "exercises" {
                outcome = SheetReader.readExercises(frame: frame, qrCorners: qrCorners, spec: spec, pupilCount: pagePupils, pageNumber: pageNo, printedStudents: printed)
            } else if kind == "term" {
                outcome = SheetReader.readTerm(frame: frame, qrCorners: qrCorners, spec: spec, pupilCount: pagePupils, pageNumber: pageNo, printedStudents: printed)
            } else {
                outcome = SheetReader.readAvailability(frame: frame, qrCorners: qrCorners, spec: spec, pageNumber: pageNo)
            }
        } else {
            return
        }
        let elapsedMs = Int64((ProcessInfo.processInfo.systemUptime - started) * 1000)
        analyzing = false
        switch outcome {
        case .failure(let err):
            cornersNorm = []
            switch err {
            case .tooDark: liveHint = l10n.t("paper-photo-too-dark")
            case .blurry: liveHint = l10n.t("paper-photo-blurry")
            case .twoSheetsInView: liveHint = l10n.t("paper-photo-two-sheets")
            case .missingCorners: liveHint = l10n.t("paper-photo-move-back")
            case .unsupportedLayout:
                stopCard = .newerLayout(onUpdate: {}, onManual: { let id = s.id; resetReading(); onSheet?(id) })
            }
        case .success(let page, let corners):
            cornersNorm = corners
            guard steadiness.isSteady(corners640: corners.map { Point2D(x: $0.x * 640, y: $0.y * 640) }, frameDurationMs: elapsedMs) else { return }
            if page.exceedsDoubtCutoff {
                let clear = page.answers.filter { $0.status == .clear }.count
                stopCard = .mostlyDoubtful(
                    clear: clear, total: page.answers.count,
                    onRetry: { stopCard = nil; steadiness.reset() },
                    onManual: { let id = s.id; resetReading(); onSheet?(id) }
                )
                return
            }
            readingSession.putPage(page, mergeUnreadOnly: rescanUnreadOnly)
            if rescanUnreadOnly {
                rescanUnreadOnly = false
                liveHint = l10n.t("paper-photo-read-complete")
                readComplete = true
                reviewingPhoto = true
                return
            }
            if (readingSession.current?.pages.count ?? 1) >= (s.pages ?? 1) {
                liveHint = l10n.t("paper-photo-read-complete")
                readComplete = true
            }
        }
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
        Text(verbatim: liveHint ?? l10n.t(paper == nil ? "scan-frame-hint" : "paper-photo-idle-hint"))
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
