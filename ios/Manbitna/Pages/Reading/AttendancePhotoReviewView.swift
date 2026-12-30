import CoreGraphics
import SwiftUI

/// Converts an in-memory grayscale crop to a CGImage without touching disk (FR-021, FR-022).
extension ImageCrop {
    func makeCGImage() -> CGImage? {
        guard width > 0, height > 0, pixels.count >= width * height else { return nil }
        let colorSpace = CGColorSpaceCreateDeviceGray()
        let data = Data(pixels.prefix(width * height)) as CFData
        guard let provider = CGDataProvider(data: data) else { return nil }
        return CGImage(
            width: width,
            height: height,
            bitsPerComponent: 8,
            bitsPerPixel: 8,
            bytesPerRow: width,
            space: colorSpace,
            bitmapInfo: CGBitmapInfo(rawValue: 0),
            provider: provider,
            decode: nil,
            shouldInterpolate: false,
            intent: .defaultIntent
        )
    }
}

private let reviewMarks: [MbAttendanceMark] = [.present, .absent, .late, .excused]
private let cropIndexByCode: [String: Int] = ["absent": 0, "late": 1, "excused": 2]

extension PaperEntry {
    var reviewSessions: [ReviewSession] {
        sessions.map { ReviewSession(id: $0.id, day: $0.day, state: $0.state, landing: $0.landing == true, students: $0.students ?? []) }
    }

    var reviewPupils: [ReviewPupil] {
        students.map { ReviewPupil(id: $0.id, name: $0.name) }
    }
}

/// Attendance photo review screen (060 Slice 1 — US2, FR-011..FR-017).
/// Parity counterpart to Android `AttendancePhotoReviewScreen.kt`.
struct AttendancePhotoReviewView: View {
    let calls: PaperCalls
    let entry: PaperEntry
    let reading: SheetReading
    let onUpdateReading: (SheetReading) -> Void
    let onRescanUnread: (() -> Void)?
    let onSaved: (PaperReview) -> Void
    let onBack: () -> Void

    @State private var work = PaperWork()
    @State private var pickedDayIndex: Int
    @State private var sentDays: Set<Int> = []
    @State private var joinedMarks: [String: String] = [:]
    @State private var expandedClearKeys: Set<String> = []
    @State private var zoomTarget: DayReviewRow?
    @State private var zoomPick: String?
    @State private var review: PaperReview?
    @State private var reviewing = false
    @State private var taken = false
    @State private var batch = UUID().uuidString.lowercased()

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    init(
        calls: PaperCalls,
        entry: PaperEntry,
        reading: SheetReading,
        onUpdateReading: @escaping (SheetReading) -> Void,
        onRescanUnread: (() -> Void)?,
        onSaved: @escaping (PaperReview) -> Void,
        onBack: @escaping () -> Void
    ) {
        self.calls = calls
        self.entry = entry
        self.reading = reading
        self.onUpdateReading = onUpdateReading
        self.onRescanUnread = onRescanUnread
        self.onSaved = onSaved
        self.onBack = onBack
        _pickedDayIndex = State(initialValue: ReadingRules.pickInitialDayIndex(sessions: entry.reviewSessions, reading: reading))
    }

    private var reviewSessions: [ReviewSession] { entry.reviewSessions }
    private var reviewPupils: [ReviewPupil] { entry.reviewPupils }
    private var pupilNames: [String: String] { Dictionary(uniqueKeysWithValues: entry.students.map { ($0.id, $0.name) }) }

    private var dayModel: DayReviewModel? {
        ReadingRules.buildDayReview(
            sessions: reviewSessions, students: reviewPupils, reading: reading, dayIndex: pickedDayIndex, joinedMarks: joinedMarks
        )
    }

    private var isSent: Bool { dayModel?.session.state == "sent" || sentDays.contains(pickedDayIndex) }
    private var isOpen: Bool { dayModel?.session.state == "open" && !isSent }

    private var exceptionMarks: [String: String] {
        guard isOpen else { return [:] }
        return ReadingRules.exceptionMarksForDay(sessions: reviewSessions, reading: reading, dayIndex: pickedDayIndex, joinedMarks: joinedMarks)
    }

    private var zoomPresented: Binding<Bool> {
        Binding(get: { zoomTarget != nil }, set: { if !$0 { zoomTarget = nil } })
    }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                if let problem = work.problem { MbBanner(kind: .error, text: problem) }
                sourceLine
                if !entry.sessions.isEmpty { dayTabs }
                stateContent
            }
            .padding(Tokens.Space.s3)
        }
        .background(theme.colors.bg)
        .safeAreaInset(edge: .bottom) { footerBar }
        .navigationTitle(entry.sheet.name)
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItem(placement: .topBarLeading) {
                Button(action: onBack) { Label(l10n.t("action-back"), systemImage: "chevron.backward") }
            }
        }
        .mbBottomSheet(isPresented: zoomPresented, title: zoomTitle) {
            zoomSheetContent
        } footer: {
            zoomSheetFooter
        }
        .mbBottomSheet(isPresented: $reviewing, title: l10n.t("paper-review")) {
            reviewSheetContent
        } footer: {
            reviewSheetFooter
        }
    }

    private var sourceLine: some View {
        let parts = [
            sheetName(entry.sheet.number, l10n, digits),
            entry.sheet.teacher.isEmpty ? nil : entry.sheet.teacher,
            dayModel?.session.day,
        ].compactMap { $0 }
        return HStack(spacing: Tokens.Space.s1) {
            MbIconImage(name: "file-text", size: 16, color: theme.colors.fg2)
            Text(verbatim: parts.joined(separator: " · "))
                .mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
        }
    }

    private var dayTabs: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: Tokens.Space.s1) {
                ForEach(Array(entry.sessions.enumerated()), id: \.offset) { idx, s in
                    let active = idx == pickedDayIndex
                    let done = s.state == "sent" || sentDays.contains(idx)
                    Button {
                        pickedDayIndex = idx
                        joinedMarks = [:]
                        expandedClearKeys = []
                        zoomTarget = nil
                        batch = UUID().uuidString.lowercased()
                    } label: {
                        HStack(spacing: Tokens.Space.s1) {
                            Text(verbatim: s.day).mbText(theme.type.small).fixedSize()
                            if done { MbIconImage(name: "check", size: 14, color: theme.colors.fg2) }
                        }
                        .foregroundStyle(active ? theme.colors.mainText : theme.colors.fg2)
                        .padding(.horizontal, Tokens.Space.s2).padding(.vertical, Tokens.Space.s3)
                        .background(active ? theme.colors.mainTint : .clear, in: RoundedRectangle(cornerRadius: theme.radius.control))
                        .opacity(s.state == "upcoming" || s.state == "cancelled" ? 0.5 : 1)
                    }
                    .buttonStyle(.plain)
                }
            }
        }
    }

    @ViewBuilder private var stateContent: some View {
        if isSent {
            MbBanner(kind: .success, text: l10n.t("paper-day-sent"))
        } else if dayModel?.session.state == "cancelled" {
            MbBanner(kind: .info, text: l10n.t("paper-error-cancelled"))
        } else if dayModel?.session.state == "upcoming" {
            MbBanner(kind: .info, text: l10n.t("paper-error-upcoming"))
        } else if isOpen, let dayModel {
            if !dayModel.takenProposed {
                MbBanner(kind: .warning, text: l10n.t("paper-taken"))
            }
            if !dayModel.unread.isEmpty { unreadCard(dayModel.unread) }
            if !dayModel.doubtful.isEmpty { doubtfulCard(dayModel.doubtful) }
            if !dayModel.joined.isEmpty { joinedCard(dayModel.joined) }
            if !dayModel.clear.isEmpty { clearCard(dayModel.clear) }
        }
    }

    private func unreadCard(_ rows: [DayReviewRow]) -> some View {
        MbListCard {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                HStack(spacing: Tokens.Space.s2) {
                    MbIconImage(name: "triangle-alert", size: 20, color: theme.colors.late)
                    Text(verbatim: digits.format(l10n.t("paper-photo-unread-count", rows.count)))
                        .mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                }
                Text(verbatim: l10n.t("paper-photo-fold-note"))
                    .mbText(theme.type.body).foregroundStyle(theme.colors.fg2)
                ForEach(rows) { row in
                    VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                        HStack {
                            Text(verbatim: pupilLabel(row)).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                            Spacer()
                            Text(verbatim: l10n.t("paper-photo-reason-unread")).mbText(theme.type.small).foregroundStyle(theme.colors.late)
                        }
                        choiceStrip(
                            selectedCode: row.answer.confirmed ? row.answer.settledValue : nil,
                            suggestedCode: nil,
                            circleCrops: []
                        ) { code in
                            onUpdateReading(ReadingRules.settleAnswer(reading, pageNumber: row.pageNumber, row: row.answer.row, day: pickedDayIndex, value: code))
                        }
                    }
                }
            }
            .padding(Tokens.Space.s4)
        }
    }

    private func doubtfulCard(_ rows: [DayReviewRow]) -> some View {
        MbListCard {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                HStack(spacing: Tokens.Space.s2) {
                    MbIconImage(name: "circle-help", size: 20, color: theme.colors.late)
                    Text(verbatim: digits.format(l10n.t("paper-photo-to-confirm-count", rows.count)))
                        .mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                }
                ForEach(rows) { row in
                    VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                        HStack {
                            Text(verbatim: pupilLabel(row)).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg).lineLimit(2)
                            Spacer()
                            Button {
                                zoomTarget = row
                                zoomPick = row.answer.settledValue ?? row.answer.proposedValue
                            } label: {
                                HStack(spacing: Tokens.Space.s1) {
                                    Text(verbatim: reasonText(row.answer.doubtReason)).mbText(theme.type.small).foregroundStyle(theme.colors.mainText)
                                    MbIconImage(name: "image", size: 16, color: theme.colors.mainText)
                                }
                                .padding(.horizontal, Tokens.Space.s2).padding(.vertical, Tokens.Space.s1)
                            }
                            .buttonStyle(.plain)
                        }
                        choiceStrip(
                            selectedCode: row.answer.confirmed ? row.answer.settledValue : nil,
                            suggestedCode: row.answer.confirmed ? nil : row.answer.proposedValue,
                            circleCrops: row.answer.circleCrops
                        ) { code in
                            onUpdateReading(ReadingRules.settleAnswer(reading, pageNumber: row.pageNumber, row: row.answer.row, day: pickedDayIndex, value: code))
                        }
                    }
                }
            }
            .padding(Tokens.Space.s4)
        }
    }

    private func joinedCard(_ pupils: [ReviewPupil]) -> some View {
        MbListCard {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                HStack(spacing: Tokens.Space.s2) {
                    MbIconImage(name: "circle-help", size: 20, color: theme.colors.mainText)
                    Text(verbatim: l10n.t("paper-photo-joined-pupils"))
                        .mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                }
                ForEach(pupils) { pupil in
                    VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                        Text(verbatim: pupil.name).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                        choiceStrip(selectedCode: joinedMarks[pupil.id], suggestedCode: nil, circleCrops: []) { code in
                            joinedMarks[pupil.id] = code
                        }
                    }
                }
            }
            .padding(Tokens.Space.s4)
        }
    }

    private func clearCard(_ rows: [DayReviewRow]) -> some View {
        let words = MbAttendanceWords.localized(l10n)
        return MbListCard {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                HStack(spacing: Tokens.Space.s2) {
                    MbIconImage(name: "circle-check", size: 20, color: theme.colors.present)
                    Text(verbatim: digits.format(l10n.t("paper-photo-clear-count", rows.count)))
                        .mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                }
                ForEach(rows) { row in
                    let expanded = expandedClearKeys.contains(row.id)
                    let code = row.answer.settledValue ?? row.answer.proposedValue
                    let mark = MbAttendanceMark(code: code)
                    VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                        Button {
                            if expanded { expandedClearKeys.remove(row.id) } else { expandedClearKeys.insert(row.id) }
                        } label: {
                            HStack(spacing: Tokens.Space.s2) {
                                Text(verbatim: pupilLabel(row)).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg).lineLimit(2)
                                Spacer()
                                MbStatusChip(kind: statusKind(mark), label: words.label(of: mark), icon: MbAttendanceMark.icon(for: mark))
                                MbIconImage(name: expanded ? "chevron-up" : "chevron-down", size: 18, color: theme.colors.fg2)
                            }
                            .frame(minHeight: 44)
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                        if expanded {
                            choiceStrip(selectedCode: code, suggestedCode: nil, circleCrops: row.answer.circleCrops) { newCode in
                                onUpdateReading(ReadingRules.settleAnswer(reading, pageNumber: row.pageNumber, row: row.answer.row, day: pickedDayIndex, value: newCode))
                            }
                        }
                    }
                }
            }
            .padding(Tokens.Space.s4)
        }
    }

    @ViewBuilder private var footerBar: some View {
        if isOpen, let dayModel {
            let ready = dayModel.remaining == 0
            let sendLabel = ready
                ? l10n.t("paper-review-send")
                : digits.format(l10n.t("paper-photo-remaining-pupils", dayModel.remaining))
            PaperFoot {
                if !dayModel.unread.isEmpty, let onRescanUnread {
                    HStack(spacing: Tokens.Space.s2) {
                        MbButton(l10n.t("paper-photo-rescan"), icon: "camera", variant: .secondary, size: .wide, action: onRescanUnread)
                        MbButton(sendLabel, icon: ready ? "clipboard-check" : nil, size: .wide, loading: work.busy, enabled: ready) {
                            openReview(sessionId: dayModel.session.id)
                        }
                    }
                } else {
                    MbButton(sendLabel, icon: ready ? "clipboard-check" : nil, size: .wide, loading: work.busy, enabled: ready) {
                        openReview(sessionId: dayModel.session.id)
                    }
                }
            }
        }
    }

    private var zoomTitle: String {
        guard let target = zoomTarget else { return "" }
        return [pupilLabel(target), dayModel?.session.day].compactMap { $0 }.joined(separator: " · ")
    }

    @ViewBuilder private var zoomSheetContent: some View {
        if let target = zoomTarget {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                if let strip = target.answer.rowContextCrop, let cg = strip.makeCGImage() {
                    Image(decorative: cg, scale: 1.0)
                        .resizable()
                        .scaledToFit()
                        .frame(maxWidth: .infinity, minHeight: 96, maxHeight: 160)
                        .padding(Tokens.Space.s2)
                        .background(theme.colors.bg, in: RoundedRectangle(cornerRadius: theme.radius.control))
                        .overlay(RoundedRectangle(cornerRadius: theme.radius.control).stroke(theme.colors.line, lineWidth: 1))
                }
                Text(verbatim: l10n.t("paper-photo-zoom-underline-hint"))
                    .mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                choiceStrip(selectedCode: zoomPick, suggestedCode: nil, circleCrops: []) { zoomPick = $0 }
            }
            .padding(Tokens.Space.s4)
        }
    }

    private var zoomSheetFooter: some View {
        let words = MbAttendanceWords.localized(l10n)
        let picked = MbAttendanceMark(code: zoomPick)
        let confirmLabel = picked.map { l10n.t("paper-photo-confirm-choice", words.label(of: $0)) } ?? l10n.t("action-confirm")
        return HStack(spacing: Tokens.Space.s2) {
            MbButton(l10n.t("action-close"), variant: .secondary, size: .wide) { zoomTarget = nil }
            MbButton(confirmLabel, icon: "check", size: .wide, enabled: zoomPick != nil) {
                guard let target = zoomTarget, let chosen = zoomPick else { return }
                onUpdateReading(ReadingRules.settleAnswer(reading, pageNumber: target.pageNumber, row: target.answer.row, day: pickedDayIndex, value: chosen))
                zoomTarget = nil
            }
        }
        .padding(Tokens.Space.s3)
    }

    @ViewBuilder private var reviewSheetContent: some View {
        if let review {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                if let problem = work.problem { MbBanner(kind: .error, text: problem) }
                Text(verbatim: l10n.t("paper-review-counts", digits.format(String(review.present)), digits.format(String(review.exceptions))))
                    .mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                MbBanner(kind: .info, text: l10n.t(review.alerts ? "paper-review-alerts" : "paper-review-quiet"))
                MbCheckbox(label: l10n.t("paper-taken"), isOn: $taken)
            }
            .padding(Tokens.Space.s4)
        }
    }

    private var reviewSheetFooter: some View {
        let canSend = taken && ReadingRules.canSendDay(
            sessions: reviewSessions, students: reviewPupils, reading: reading,
            dayIndex: pickedDayIndex, joinedMarks: joinedMarks, takenConfirmed: taken
        )
        return MbButton(l10n.t("paper-confirm"), size: .wide, loading: work.busy, enabled: canSend) {
            guard let session = dayModel?.session else { return }
            work.run(l10n.t("paper-error-register")) {
                let saved = try await calls.attendance(
                    entry.sheet.id, batch: batch, session: session.id, taken: taken, preview: false, marks: exceptionMarks, fromPhoto: true
                )
                sentDays.insert(pickedDayIndex)
                reviewing = false
                batch = UUID().uuidString.lowercased()
                let hasMoreOpen = entry.sessions.indices.contains { !sentDays.contains($0) && entry.sessions[$0].state == "open" }
                if !hasMoreOpen { onSaved(saved) }
            }
        }
        .padding(Tokens.Space.s3)
    }

    private func choiceStrip(
        selectedCode: String?,
        suggestedCode: String?,
        circleCrops: [ImageCrop],
        onSelect: @escaping (String) -> Void
    ) -> some View {
        let words = MbAttendanceWords.localized(l10n)
        return HStack(spacing: Tokens.Space.s1) {
            ForEach(reviewMarks, id: \.rawValue) { mark in
                let isSelected = selectedCode == mark.code
                let isSuggested = !isSelected && suggestedCode == mark.code
                let tint = theme.colors.markColor(mark)
                let cropIdx = cropIndexByCode[mark.code]
                let crop = cropIdx.flatMap { circleCrops.indices.contains($0) ? circleCrops[$0] : nil }
                Button { onSelect(mark.code) } label: {
                    VStack(spacing: Tokens.Space.s1) {
                        if let crop, let cg = crop.makeCGImage() {
                            Image(decorative: cg, scale: 1.0)
                                .resizable()
                                .scaledToFill()
                                .frame(width: 32, height: 32)
                                .clipShape(RoundedRectangle(cornerRadius: 6))
                        } else {
                            MbIconImage(name: mark.icon, size: 18, color: isSelected ? theme.colors.onMain : tint)
                        }
                        Text(verbatim: words.label(of: mark))
                            .mbText(theme.type.small)
                            .foregroundStyle(isSelected ? theme.colors.onMain : theme.colors.fg)
                            .lineLimit(1)
                    }
                    .frame(maxWidth: .infinity, minHeight: 52)
                    .padding(.horizontal, Tokens.Space.s1).padding(.vertical, Tokens.Space.s2)
                    .background(isSelected ? tint : theme.colors.bg, in: RoundedRectangle(cornerRadius: theme.radius.control))
                    .overlay(
                        RoundedRectangle(cornerRadius: theme.radius.control)
                            .stroke(isSelected || isSuggested ? tint : theme.colors.line, lineWidth: isSuggested ? 2 : 1)
                    )
                }
                .buttonStyle(.plain)
                .accessibilityAddTraits(isSelected ? .isSelected : [])
            }
        }
    }

    private func openReview(sessionId: String) {
        work.run(l10n.t("paper-error-register")) {
            taken = false
            review = try await calls.attendance(
                entry.sheet.id, batch: batch, session: sessionId, taken: true, preview: true, marks: exceptionMarks, fromPhoto: true
            )
            reviewing = true
        }
    }

    private func pupilLabel(_ row: DayReviewRow) -> String {
        row.answer.studentId.flatMap { pupilNames[$0] } ?? digits.format(String(row.answer.row + 1))
    }

    private func reasonText(_ reason: DoubtReason?) -> String {
        switch reason {
        case .multiple: l10n.t("paper-photo-reason-double")
        case .multipleUnderlined: l10n.t("paper-photo-reason-double-underlined")
        case .faint: l10n.t("paper-photo-reason-faint")
        case .unread, nil: l10n.t("paper-photo-reason-unread")
        }
    }

    private func statusKind(_ mark: MbAttendanceMark?) -> MbStatusKind {
        switch mark {
        case .present: .present
        case .absent: .absent
        case .late: .late
        case .excused: .excused
        case nil: .unmarked
        }
    }
}
