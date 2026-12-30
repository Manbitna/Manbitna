import SwiftUI

/// The attendance register (P37; Android `RegisterScreen`/`RegisterContent`, 004 T109/T150, 012 US2,
/// 015 FR-024, FR-025, FR-034): a focused task frame, a progress card, unmarked pupils first, four one-tap
/// marks per pupil and a sticky send bar. Marks, undo, sending and submitting go through `RegisterModel`.
///
/// The delivery states read differently (015 FR-024): marks saved on this phone, marks the school
/// received while the register is still open, and a final register the school accepted. Every refusal has
/// its own recovery text: the pupils still to mark by name, an expired sign-in, a role that ended, a
/// register submitted elsewhere, a lost connection.
struct RegisterPage: View {
    let context: PageContext
    let sessionId: String

    @State private var model: RegisterModel?
    @State private var cardScanner: CheckInModel?
    @State private var scanInfo: ScanClassInfo?

    @Environment(\.scenePhase) private var scenePhase
    @Environment(\.layoutDirection) private var direction

    init(context: PageContext, sessionId: String) {
        self.context = context
        self.sessionId = sessionId
        _model = State(initialValue: RegisterModel.make(app: context.app))
    }

    private var offline: OfflineWork { context.app.offline }

    var body: some View {
        Group {
            if let model, let register = model.register, register.session.id == sessionId {
                let canScanCards = register.canScanCards == true && register.can.write && model.savedCopyAt == nil
                if context.app.access?.office == true && !register.can.write {
                    RegisterOfficeList(model: model, register: register, context: context)
                } else {
                    RegisterContent(
                        model: model, register: register, context: context,
                        onScanCard: canScanCards ? { openCardScanner($0) } : nil
                    )
                }
            } else if case .problem(let refusal) = model?.problem, refusal.code == "session_in_future" {
                UpcomingLessonView(context: context, sessionId: sessionId)
            } else {
                RegisterLoading(model: model, sessionId: sessionId, context: context)
            }
        }
        .fullScreenCover(
            isPresented: Binding(get: { cardScanner != nil }, set: { if !$0 { cardScanner = nil } }),
            onDismiss: { Task { await model?.open(sessionId) } }
        ) {
            if let cardScanner {
                NavigationStack {
                    CheckInView(model: cardScanner, info: scanInfo, zone: context.app.context?.school.timezone, onBack: { self.cardScanner = nil })
                }
                // A cover does not inherit the reading direction of the page below it.
                .environment(\.layoutDirection, direction)
            }
        }
        // Marks in progress: no pull (028 FR-037); Back from a page opened here does not open the register again.
        .mbLoad(id: offline.contentRevision, owner: model, name: "open", refreshable: false) {
            await model?.open(sessionId)
            // A lesson still to come is an answer, not a failure to try again.
            if case .problem(let refusal) = model?.problem { return refusal.code == "session_in_future" }
            return model?.problem == nil
        }
        .task(id: offline.stateRevision) { await model?.answered() }
        .onChange(of: scenePhase) { _, phase in
            if phase == .active { Task { await model?.onResume() } }
        }
        .onDisappear { model?.screenLeft() }
    }
    private func openCardScanner(_ info: ScanClassInfo) {
        guard let membershipId = context.app.context?.membershipId else { return }
        scanInfo = info
        cardScanner = CheckInModel(
            api: LiveCheckInAPI(api: context.app.api, membershipId: membershipId), mode: .session(sessionId)
        )
        // What waits on this phone goes first, so a card never meets a row the school still sees blank.
        Task { await model?.retrySend() }
    }

}

/// A sent or read-only register as the office reads it, on the data view (046): everyone, the absent, the late.
/// The register is already on the phone, so the views and the search narrow it here.
private struct RegisterOfficeList: View {
    let model: RegisterModel
    let register: RegisterSnapshot
    let context: PageContext

    @State private var list: MbDataList<RosterPupil>
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    init(model: RegisterModel, register: RegisterSnapshot, context: PageContext) {
        self.model = model
        self.register = register
        self.context = context
        _list = State(initialValue: MbDataList { query, _ in
            let roster = model.register?.roster ?? []
            let needle = query["q"] ?? ""
            func marked(_ pupil: RosterPupil, _ view: String) -> Bool { view == "all" || pupil.mark?.rawValue == view }
            let kept = roster.filter {
                marked($0, query["view"] ?? "all") && (needle.isEmpty || $0.name.localizedCaseInsensitiveContains(needle))
            }
            let views = ["all", "absent", "late"].map { key in (key, roster.count { marked($0, key) }) }
            return MbDataPage(items: kept, views: views, total: kept.count)
        })
    }

    private var title: String {
        let school = context.app.context?.school
        let day = LocalDate(iso: register.session.sessionDate).map {
            formatDayDate($0, language: l10n.language.rawValue, monthNames: school?.monthNames, digits: digits)
        } ?? register.session.sessionDate
        return "\(register.session.group.label) · \(day)"
    }

    var body: some View {
        let words = registerWords(register.labels, l10n)
        let names = Dictionary(register.roster.map { ($0.studentId, $0.name) }, uniquingKeysWith: { first, _ in first })
        VStack(spacing: 0) {
            MbTopBar(title: title, onBack: context.back)
            ForEach(model.banners(
                l10n: l10n, names: names,
                onRetry: { Task { await model.retrySend() } }, onDiscard: { Task { await model.discardUnsent() } },
                onCorrect: { context.open(SchoolRoute(.Correction, id: register.session.id, relatedId: $0)) }
            )) { banner in
                RegisterBannerView(banner: banner)
                    .padding(.horizontal, Tokens.Space.s4)
                    .padding(.top, Tokens.Space.s2)
            }
            MbDataListView(
                list: list, rows: list.page.items.map { row($0, words) }, emptyText: l10n.t("records-no-pupils"),
                views: list.page.views.map { MbViewTab(key: $0.key, label: l10n.t("register-view-\($0.key)"), count: $0.count) },
                searchLabel: l10n.t("groups-roster-search"),
                onOpen: context.app.access?.allows(.StudentRecord) == true
                    ? { context.open(SchoolRoute(.StudentRecord, id: $0.id)) } : nil,
                title: title,
                document: { [attendance = context.app.api.attendance, membershipId = context.app.context?.membershipId ?? "",
                             sessionId = register.session.id] state throws(APIError) in
                    try await printRegister(attendance, membershipId: membershipId, sessionId: sessionId, state)
                }
            )
        }
        .background(theme.colors.bg)
        .toolbar(.hidden, for: .navigationBar)
        .task(id: register.roster) { await list.load() }
    }

    private func row(_ pupil: RosterPupil, _ words: MbAttendanceWords) -> MbDataRow {
        let id = pupil.studentId
        return MbDataRow(
            id: id, title: pupil.name,
            second: [
                pupil.activity == true ? l10n.t("activities-register-mark") : nil,
                pupil.announced == true ? l10n.t("absence-notice-register-mark") : nil,
                model.corrected.contains(id) ? l10n.t("register-corrected-flag") : nil,
            ].compactMap { $0 }.joined(separator: " · "),
            chip: pupil.mark.map { MbDataChip(kind: MbStatusKind(mark: $0.uiMark), label: words.label(of: $0.uiMark)) },
            // In the menu, so the whole name shows and namesakes can be told apart.
            menu: [
                register.can.correct ? MbDataAction(label: l10n.t("register-correct-action"), icon: "pencil") {
                    context.open(SchoolRoute(.Correction, id: register.session.id, relatedId: id))
                } : nil,
                context.app.access?.allows(.PupilAttendance) == true
                    ? MbDataAction(label: l10n.t("pupil-attendance-title"), icon: "clipboard-check") {
                        context.open(SchoolRoute(.PupilAttendance, id: id))
                    } : nil,
            ].compactMap { $0 }
        )
    }
}

/// Task frame while the register loads, or with the reason it could not open. When the school refused the
/// register and marks made on this phone can no longer be sent (the role ended), the way out is here too.
private struct RegisterLoading: View {
    let model: RegisterModel?
    let sessionId: String
    let context: PageContext

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    var body: some View {
        let unsendable = model?.syncState == .needsDiscardConfirm && (model?.unsentMarks ?? 0) > 0
        VStack(spacing: 0) {
            MbHeaderBand {
                HStack(spacing: Tokens.Space.s3) {
                    MbBandButton(icon: "arrow-left", label: l10n.t("action-back"), action: context.back)
                    MbBandTitle(text: l10n.t("register-scope-session"))
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                .padding(.top, Tokens.Space.s1)
            }
            VStack(spacing: Tokens.Space.s3) {
                if unsendable {
                    MbBanner(
                        kind: .error, text: l10n.t("android-register-role-ended"),
                        actionLabel: l10n.t("register-discard-pending"),
                        onAction: { Task { await model?.discardUnsent() } }
                    )
                } else if let problem = model?.problem {
                    MbBanner(
                        kind: .error, text: problem.userMessage(l10n), actionLabel: l10n.t("sync-retry"),
                        onAction: { Task { await model?.open(sessionId) } }
                    )
                    if case .problem(let refusal) = problem, refusal.code == "session_cancelled" {
                        SessionCancelEntry(context: context, sessionId: sessionId)
                    }
                } else {
                    MbSkeleton(rows: 4)
                }
            }
            .padding(Tokens.Space.s4)
            Spacer(minLength: 0)
        }
        .background(theme.colors.bg)
        // As Android and Home (028 M02, M04): the green band is the header, from the top of the screen, with its own back.
        .toolbar(.hidden, for: .navigationBar)
    }
}

private struct RegisterContent: View {
    let model: RegisterModel
    let register: RegisterSnapshot
    let context: PageContext
    let onScanCard: ((ScanClassInfo) -> Void)?

    @State private var notes: RegisterNotes? // 040 behaviour notes
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits
    @Environment(\.dynamicTypeSize) private var typeSize

    /// How far the progress card rides up into the header band.
    private static let overlap: CGFloat = 34

    private var school: VerifiedSchool? { context.app.context?.school }
    private var largeText: Bool { typeSize >= .xxxLarge }
    private var sessionId: String { register.session.id }

    var body: some View {
        let words = registerWords(register.labels, l10n)
        let counts = MbMarkCounts.of(register.roster.map { model.marks[$0.studentId].map(\.uiMark) })
        let markedOfTotal = l10n.t("register-marked-of-total", digits.format(counts.marked), digits.format(counts.total))
        let names = Dictionary(register.roster.map { ($0.studentId, $0.name) }, uniquingKeysWith: { first, _ in first })
        let banners = model.banners(
            l10n: l10n, names: names,
            onRetry: { Task { await model.retrySend() } }, onDiscard: { Task { await model.discardUnsent() } },
            onCorrect: { context.open(SchoolRoute(.Correction, id: sessionId, relatedId: $0)) }
        )
        let spotlight = RegisterSuggestion.of(
            prefill: context.route.prefill, names: names, marks: model.marks, canWrite: register.can.write,
            submitted: register.status == "submitted"
        )
        ScrollViewReader { proxy in
            MbTaskScaffold(
                title: register.session.group.label,
                backLabel: l10n.t("action-back"),
                overline: l10n.t("register-overline", dayLabel),
                bandBottomPadding: Self.overlap + Tokens.Space.s3,
                onBack: context.back
            ) {
                if let onScanCard {
                    MbBandButton(icon: "camera", label: l10n.t("scan-this-class")) { onScanCard(scanInfo) }
                        .accessibilityIdentifier("register-show-code")
                }
                // 038 FR-052: cancelling is in the header's menu.
                if model.savedCopyAt == nil { SessionCancelMenu(context: context, sessionId: sessionId) }
            } bandExtras: {
                MbChipFlowLayout(spacing: 6, lineSpacing: 6) { chips }
                    .padding(.top, Tokens.Space.s3)
            } content: {
                MbRegisterProgress(
                    counts: counts, markedOfTotal: markedOfTotal, words: words // what is left is said once, above the action (028 FR-026)
                )
                .padding(.horizontal, Tokens.Space.s4)
                .pullUp(Self.overlap)
                .accessibilityIdentifier("register-progress")
                EndedRoleNotice(offline: context.app.offline, monthNames: school?.monthNames)
                if model.extra != nil {
                    ExtraSessionPanel(context: context, sessionId: sessionId)
                        .padding(.horizontal, Tokens.Space.s4)
                        .padding(.top, Tokens.Space.s3)
                }
                ForEach(banners) { banner in
                    RegisterBannerView(banner: banner)
                        .padding(.horizontal, Tokens.Space.s4)
                        .padding(.top, Tokens.Space.s3)
                }
                if let notes { RegisterNoteRefusals(notes: notes) } // 040 behaviour notes
                if let spotlight {
                    MbBanner(kind: .info, text: suggestionText(spotlight.suggestion))
                        .padding(.horizontal, Tokens.Space.s4)
                        .padding(.top, Tokens.Space.s3)
                        .accessibilityIdentifier("register-suggestion")
                }
                sections(words: words, counts: counts, highlighted: spotlight?.studentId)
            } actionBar: {
                footer(counts: counts)
            }
            // 044 FR-014: the pupil Spotlight asked for is scrolled into view once, when the register is first shown.
            .task(id: spotlight?.studentId) {
                guard let id = spotlight?.studentId else { return }
                try? await Task.sleep(for: .milliseconds(250))
                withAnimation { proxy.scrollTo(Self.rowKey(id), anchor: .center) }
            }
        }
        // As Android and Home (028 M02, M04): the green band is the header, from the top of the screen, with its own back.
        .overlay(alignment: .top) { MbStatusBarBand() }
        .toolbar(.hidden, for: .navigationBar)
        .registerNotes(notes) // 040 behaviour notes
        .mbLoad(id: sessionId, refreshable: false) { await startNotes() }
    }

    /// 040 behaviour notes: notes from the rows of a register this person writes; the pupils' compose words are
    /// prefetched while the register came from the school (not from the saved copy).
    private func startNotes() async {
        guard register.can.write, let membershipId = context.app.context?.membershipId else { return }
        let notes = RegisterNotes(
            service: BehaviourService(api: context.app.api, membershipId: membershipId), store: context.app.offline.store,
            owner: model.owner, sessionId: sessionId, groupId: register.session.group.id,
            deliver: { [model] in _ = await model.retrySend() }
        )
        self.notes = notes
        await notes.refresh(fromSchool: model.savedCopyAt == nil)
        if model.savedCopyAt == nil { await notes.prefetch(register.roster.map(\.studentId)) }
    }

    /// What the class scanner says about the lesson, with its late sentence (028 M05).
    private var scanInfo: ScanClassInfo {
        let day = LocalDate(iso: register.session.sessionDate).map {
            formatDayDate($0, language: l10n.language.rawValue, monthNames: school?.monthNames, digits: digits)
        } ?? register.session.sessionDate
        let time = timeRange(register.session.startTime, register.session.endTime, digits)
        return ScanClassInfo(
            group: register.session.group.label,
            dateLine: [day, time, model.room].compactMap { $0 }.joined(separator: " · "),
            teacher: register.teacherOfRecord.name.isEmpty ? nil : register.teacherOfRecord.name,
            endTime: isolate(digits.format(String(register.session.endTime.prefix(5)))),
            late: ScanLate.at(now: Date(), alertUntil: WireTime.date(register.arrivalAlertUntil))
        )
    }

    // MARK: Footer

    /// What is left, how far along, and the one action that moves on (028 FR-026): mark the rest present while
    /// any are blank, send once none are. Undo reverts only that last mark-the-rest.
    private func footer(counts: MbMarkCounts) -> some View {
        let blank = counts.unmarked
        let done = counts.total > 0 ? Double(counts.marked) / Double(counts.total) : 0
        // Only announced pupils left: nothing to fill, so sending says who still needs a mark (059 FR-008).
        let canMarkRest = register.can.write && register.roster.contains { $0.announced != true && model.marks[$0.studentId] == nil }
        return VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            GeometryReader { proxy in
                Capsule().fill(theme.colors.line)
                    .overlay(alignment: .leading) { Capsule().fill(theme.colors.main).frame(width: proxy.size.width * done) }
            }
            .frame(height: 6)
            .accessibilityHidden(true)
            Text(verbatim: blank > 0 ? l10n.t("register-remaining", digits.format(blank)) : l10n.t("register-all-marked"))
                .mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                .lineLimit(largeText ? 3 : 1)
                .accessibilityIdentifier("register-remaining")
            syncLine
            HStack(spacing: Tokens.Space.s2) {
                if register.can.write && !model.undoIds.isEmpty {
                    MbButton(l10n.t("register-undo"), variant: .quiet, icon: "undo-2") { Task { await model.undoMarkRemaining() } }
                        .accessibilityIdentifier("register-undo")
                }
                if canMarkRest {
                    MbButton(l10n.t("register-mark-rest"), size: .wide) { Task { await model.markRemainingPresent() } }
                        .accessibilityIdentifier("register-mark-remaining")
                } else if register.can.submit {
                    submitButton(size: .wide)
                }
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    // MARK: Header

    private var dayLabel: String {
        LocalDate(iso: register.session.sessionDate).map {
            formatDayDate($0, language: l10n.language.rawValue, monthNames: school?.monthNames, digits: digits)
        } ?? register.session.sessionDate
    }

    @ViewBuilder private var chips: some View {
        // 039 FR-017: the word and the plus, never colour alone; the type follows it.
        if let extra = model.extra { MbBandChip(text: "\(l10n.t("extra-mark")) · \(extra.type)", icon: "plus") }
        if let room = model.room { MbBandChip(text: room, icon: "school") }
        MbBandChip(text: timeRange(register.session.startTime, register.session.endTime, digits), icon: "clock")
        if register.scope == "day" { MbBandChip(text: l10n.t("register-scope-daily"), icon: "calendar") }
    }

    // MARK: Sticky bar

    /// What the bar says about delivery; "marked of total" until something was saved or sent.
    @ViewBuilder private var syncLine: some View {
        let receivedAt = model.lastReceivedAt.flatMap { registerClock($0, zone: school?.timezone, digits: digits) }
        let label = MbSyncState.registerLabel(
            state: MbSyncState(model.syncState), submitted: register.status == "submitted", receivedAt: receivedAt,
            hasReceipt: model.lastReceivedAt != nil, l10n: l10n
        )
        if let label {
            MbSyncIndicator(
                state: MbSyncState(model.syncState), textOverride: label,
                onRetry: { Task { await model.retrySend() } }
            )
            .accessibilityIdentifier("register-sync")
        }
    }

    private func submitButton(size: MbButtonSize) -> some View {
        MbButton(
            l10n.t("register-submit"), icon: "send", size: size, loading: model.isSubmitting,
            enabled: model.syncState != .submittedLocal
        ) {
            Task { if await model.submit() { await model.open(sessionId) } }
        }
        .accessibilityIdentifier("register-submit")
    }

    // MARK: Pupils

    private static func rowKey(_ id: String) -> String { "register-pupil-\(id)" }

    /// 044 FR-014: what the register says about the pupil Spotlight opened it for; the mark is only suggested.
    private func suggestionText(_ suggestion: RegisterSuggestion) -> String {
        switch suggestion {
        case .suggest(let name):
            "\(l10n.t("spotlight-register-suggest", isolate(name))) \(l10n.t("spotlight-register-suggest-hint"))"
        case .already(let name): l10n.t("spotlight-register-already", isolate(name))
        case .submitted: l10n.t("spotlight-register-submitted")
        }
    }

    @ViewBuilder private func sections(words: MbAttendanceWords, counts: MbMarkCounts, highlighted: String?) -> some View {
        let first = Array(model.order.prefix(model.unmarkedAtOpen))
        let second = Array(model.order.dropFirst(model.unmarkedAtOpen))
        let byId = Dictionary(register.roster.map { ($0.studentId, $0) }, uniquingKeysWith: { first, _ in first })
        let needsMark = Set(model.missingStudentIds)
        if !first.isEmpty {
            sectionHead(
                title: l10n.t(counts.unmarked == first.count ? "register-section-unmarked" : "students-list-label"),
                count: counts.unmarked == first.count ? counts.unmarked : nil
            ) {
                EmptyView()
            }
            ForEach(first, id: \.self) { id in
                pupilRow(id, pupil: byId[id], words: words, last: id == first.last, needsMark: needsMark.contains(id), suggests: id == highlighted)
                    .background(id == highlighted ? theme.colors.mainTint : .clear)
                    .id(Self.rowKey(id))
            }
        }
        if !second.isEmpty {
            sectionHead(title: l10n.t("register-section-marked"), count: second.count) {
                Text(verbatim: l10n.t("register-section-marked-hint")).mbText(theme.type.caption).foregroundStyle(theme.colors.fg2)
            }
            ForEach(second, id: \.self) { id in
                pupilRow(id, pupil: byId[id], words: words, last: id == second.last, needsMark: needsMark.contains(id), suggests: id == highlighted)
                    .background(id == highlighted ? theme.colors.mainTint : .clear)
                    .id(Self.rowKey(id))
            }
        }
        Color.clear.frame(height: Tokens.Space.s6)
    }

    /// A section heading with its count and a hint, which wraps below at large text.
    private func sectionHead<Trailing: View>(title: String, count: Int?, @ViewBuilder trailing: () -> Trailing) -> some View {
        let colors = theme.colors
        return MbChipFlowLayout(spacing: Tokens.Space.s2, lineSpacing: Tokens.Space.s2) {
            HStack(spacing: Tokens.Space.s2) {
                Text(verbatim: title).mbText(theme.type.heading).foregroundStyle(colors.fg)
                    .accessibilityAddTraits(.isHeader)
                if let count {
                    Text(verbatim: isolate(digits.format(count)))
                        .mbText(theme.type.caption).foregroundStyle(colors.fg2)
                        .padding(.horizontal, 9).padding(.vertical, 2)
                        .background(colors.line, in: Capsule())
                }
            }
            trailing()
        }
        .padding(.horizontal, Tokens.Space.s4)
        .padding(.top, Tokens.Space.s4)
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    /// What the school knows beside the mark, none of which marks the pupil: on an activity (047), announced absent (059).
    private func flags(_ pupil: RosterPupil) -> [String] {
        [
            pupil.activity == true ? l10n.t("activities-register-mark") : nil,
            pupil.announced == true ? l10n.t("absence-notice-register-mark") : nil,
        ].compactMap { $0 }
    }

    /// `suggests`: 044 FR-014, the pupil Spotlight opened the register for; "absent" is outlined, never recorded.
    @ViewBuilder private func pupilRow(
        _ id: String, pupil: RosterPupil?, words: MbAttendanceWords, last: Bool, needsMark: Bool, suggests: Bool = false
    ) -> some View {
        let name = pupil?.name ?? ""
        let mark = model.marks[id]
        let scanned = pupil?.source?.hasPrefix("check_in_") == true && pupil?.mark == mark
        if register.can.write {
            VStack(alignment: .leading, spacing: 0) {
                // A tap on the selected mark keeps it: clearing a mark is not a register action (004).
                // Above the name: below the row's divider it would read as the next pupil's.
                if let flags = pupil.map(flags), !flags.isEmpty {
                    Text(verbatim: flags.joined(separator: " · ")).mbText(theme.type.caption).foregroundStyle(theme.colors.fg2).padding(.top, Tokens.Space.s2)
                }
                MbRegisterRow(
                    studentName: name, mark: mark?.uiMark, words: words, showDivider: !last,
                    noteCount: notes?.counts[id], onNote: notes.map { notes in { notes.open(id) } }, // 040 behaviour notes
                    suggested: suggests ? .absent : nil
                ) { tapped in
                    if let picked = RegisterMark(ui: tapped) { Task { await model.setMark(id, picked) } }
                }
                if scanned {
                    Text(verbatim: l10n.t("register-scanned-flag")).mbText(theme.type.caption).foregroundStyle(theme.colors.fg2)
                }
                // The school still needs this pupil's mark before it takes the register (015 FR-025).
                if needsMark && mark == nil {
                    Text(verbatim: l10n.t("android-register-needs-mark"))
                        .mbText(theme.type.small).fontWeight(.semibold).foregroundStyle(theme.colors.absent)
                }
            }
            .padding(.horizontal, Tokens.Space.s4)
        } else {
            // The row itself opens the correction (DESIGN.md «Lists»).
            Button {
                context.open(SchoolRoute(.Correction, id: sessionId, relatedId: id))
            } label: {
                HStack(spacing: Tokens.Space.s2) {
                    readRow(name, mark: mark, pupil: pupil, scanned: scanned, corrected: model.corrected.contains(id), words: words)
                    if register.can.correct { MbChevron() }
                }
                .padding(.horizontal, Tokens.Space.s4)
                .padding(.vertical, Tokens.Space.s2)
                .frame(maxWidth: .infinity, minHeight: 56, alignment: .leading)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .allowsHitTesting(register.can.correct)
            .accessibilityElement(children: .combine)
            .accessibilityRemoveTraits(register.can.correct ? [] : .isButton)
            .accessibilityHint(register.can.correct ? l10n.t("register-correct-action") : "")
            .accessibilityIdentifier("register-pupil")
        }
    }

    /// The name, whole, over its chips.
    private func readRow(
        _ name: String, mark: RegisterMark?, pupil: RosterPupil?, scanned: Bool, corrected: Bool, words: MbAttendanceWords
    ) -> some View {
        HStack(spacing: Tokens.Space.s2) {
            Text(verbatim: name).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                .multilineTextAlignment(.leading)
                .frame(maxWidth: .infinity, alignment: .leading)
            VStack(alignment: .trailing, spacing: Tokens.Space.s1) {
                MbStatusChip(kind: MbStatusKind(mark: mark?.uiMark), label: words.label(of: mark?.uiMark))
                ForEach(pupil.map(flags) ?? [], id: \.self) { MbStatusChip(kind: .neutral, label: $0) }
                if scanned {
                    MbStatusChip(kind: .neutral, label: l10n.t("register-scanned-flag"))
                }
                if corrected {
                    MbStatusChip(kind: .neutral, label: l10n.t("register-corrected-flag"))
                }
            }
        }
    }
}
