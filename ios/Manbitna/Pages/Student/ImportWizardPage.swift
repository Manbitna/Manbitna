import QuickLook
import SwiftUI
import UniformTypeIdentifiers

/// The spreadsheet import wizard (Android `ImportWizardScreen`; 002 T086; US3, FR-013..FR-015): file
/// choice with the system document picker, matching of the columns, chunked upload, preview with the
/// office's decisions, confirmation and the resumable apply.
struct ImportWizardPage: View {
    let page: StudentPageContext
    let resumeBatchId: String?

    @State private var model: ImportWizardModel
    @State private var choosing = false
    @State private var confirming = false
    /// The rows left out, shown with the system's share and save.
    @State private var leftOut: URL?
    @State private var cancelling = false
    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme
    @Environment(\.schoolDigits) private var digits

    init(page: StudentPageContext, resumeBatchId: String?) {
        self.page = page
        self.resumeBatchId = resumeBatchId
        _model = State(initialValue: ImportWizardModel(service: page.service, withPhone: page.access.contacts))
    }

    private var format: StudentFormat { StudentFormat(app: page.app, l10n: l10n, digits: digits) }

    private static let fileTypes: [UTType] =
        [.commaSeparatedText, .plainText, UTType("org.openxmlformats.spreadsheetml.sheet"), UTType(filenameExtension: "xlsx")]
        .compactMap { $0 }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s4) {
                if !model.withPhone { MbBanner(kind: .info, text: l10n.t("import-phone-ignored")) }
                if let error = model.error { MbBanner(kind: .error, text: error.message(l10n)) }
                stepContent
            }
            .padding(Tokens.Space.s4)
        }
        .background(theme.colors.bg)
        // A wizard in progress: no pull (028 FR-037).
        .mbLoad(id: resumeBatchId, owner: model, refreshable: false) { () async -> Void in
            if let resumeBatchId { await model.resumeBatch(resumeBatchId) } else { await model.loadOpenBatch() }
        }
        .toolbar {
            ToolbarItem(placement: .topBarTrailing) {
                MbButton(l10n.t("import-history-title"), variant: .quiet) { page.open(.ImportHistory) }
            }
        }
        .fileImporter(isPresented: $choosing, allowedContentTypes: Self.fileTypes) { result in
            switch result {
            case .success(let url): read(url)
            case .failure: model.fileUnreadable()
            }
        }
        .mbDialog(
            isPresented: $confirming, title: l10n.t("import-confirm-title"),
            message: l10n.t("import-confirm-body", format.number(model.batch?.rowsReady ?? 0), format.number(model.batch?.rowsError ?? 0)),
            confirmLabel: l10n.t("import-confirm-yes"), cancelLabel: l10n.t("action-back")
        ) { Task { await model.confirmAndApply(skipErrors: true) } }
        .mbDialog(
            isPresented: $cancelling, title: l10n.t("import-cancel-title"), message: l10n.t("import-cancel-body"),
            confirmLabel: l10n.t("import-cancel-yes"), cancelLabel: l10n.t("action-back"), destructive: true
        ) { Task { await model.cancel() } }
        .quickLookPreview($leftOut)
        // The file names pupils and parents: it does not outlive its preview.
        .onChange(of: leftOut) { shown, now in if now == nil, let shown { try? FileManager.default.removeItem(at: shown) } }
        .onChange(of: model.error) { _, error in
            if case .failure(let failure) = error { page.report(failure) }
        }
    }

    // MARK: File

    private func chooseFile() {
        #if DEBUG
        // UI tests hand the picker a file by path: the system document picker is not drivable.
        if let path = ProcessInfo.processInfo.environment["MANBITNA_UI_IMPORT_FILE"] {
            read(URL(fileURLWithPath: path))
            return
        }
        #endif
        choosing = true
    }

    private func read(_ url: URL) {
        let scoped = url.startAccessingSecurityScopedResource()
        defer { if scoped { url.stopAccessingSecurityScopedResource() } }
        do {
            let bytes = try Data(contentsOf: url)
            model.filePicked(name: url.lastPathComponent, bytes: bytes)
        } catch {
            model.fileUnreadable()
        }
    }

    // MARK: Steps

    @ViewBuilder private var stepContent: some View {
        switch model.step {
        case .pickFile: pickFile
        case .mapping: mapping
        case .uploading: uploading
        case .preview: preview
        case .applying: applying
        case .completed: completed
        case .cancelled: MbBanner(kind: .info, text: l10n.t("import-cancelled-note"))
        }
    }

    private var pickFile: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s4) {
            Text(verbatim: l10n.t("import-intro")).mbText(theme.type.body).foregroundStyle(theme.colors.fg)
            if let open = model.openBatch {
                MbBanner(
                    kind: .info, text: l10n.t("import-open-banner", open.fileName), actionLabel: l10n.t("import-open-resume"),
                    onAction: { Task { await model.resumeBatch(open.batchId) } }
                )
                .accessibilityIdentifier("import-open-banner")
            } else {
                MbFilePicker(
                    label: l10n.t("import-file-label"), buttonLabel: l10n.t("import-file-choose"),
                    help: l10n.t("import-file-help", format.number(CsvReader.maxRows)), onPick: chooseFile
                )
            }
        }
    }

    @ViewBuilder private var mapping: some View {
        if let parsed = model.parsed {
            MbFilePicker(
                label: l10n.t("import-file-label"), pickedFile: MbPickedFile(
                    name: model.fileName, sizeLabel: l10n.t("import-mapping-read", format.number(parsed.rows.count))
                ),
                buttonLabel: l10n.t("import-file-choose"), onPick: chooseFile
            )
            StudentSectionTitle(text: l10n.t("import-mapping-title"))
            MbSelect(
                label: l10n.t("import-date-format-label"),
                options: StudentSchemas.ImportBatchCreate.DateFormatPayload.allCases.map {
                    MbOption(id: $0.rawValue, label: StudentLabels.dateFormat($0, l10n))
                },
                selectedId: model.dateFormat.rawValue
            ) { if let value = StudentSchemas.ImportBatchCreate.DateFormatPayload(rawValue: $0) { model.dateFormat = value } }
            let columns = [MbOption(id: "", label: l10n.t("import-mapping-none"))]
                + parsed.header.enumerated().map { index, name in
                    MbOption(id: String(index), label: name.isEmpty ? format.number(index + 1) : name)
                }
            ForEach(model.targets, id: \.self) { target in
                MbSelect(
                    label: l10n.t(Self.fieldLabelKey(target)), options: columns,
                    selectedId: model.column(of: target).map(String.init) ?? ""
                ) { chosen in
                    if let column = Int(chosen) {
                        model.setColumnMapping(column: column, target: target)
                    } else if let current = model.column(of: target) {
                        model.setColumnMapping(column: current, target: nil)
                    }
                }
            }
            MbButton(l10n.t("import-start"), size: .wide, loading: model.busy) { Task { await model.uploadAndAnalyse() } }
        }
    }

    /// The Fluent id of the label of an import field (`s.name_ar` is "import-field-student-name-ar").
    static func fieldLabelKey(_ target: String) -> String {
        let parts = target.split(separator: ".", maxSplits: 1).map(String.init)
        guard parts.count == 2 else { return target }
        let who = parts[0] == "s" ? "student" : "guardian"
        return "import-field-\(who)-\(parts[1].replacingOccurrences(of: "_", with: "-"))"
    }

    @ViewBuilder private var uploading: some View {
        if model.busy {
            let total = model.parsed?.rows.count ?? model.batch?.rowsExpected ?? 0
            let done = min(model.chunksUploaded * CsvReader.chunkSize, total)
            MbBanner(kind: .info, text: l10n.t("import-progress-upload", format.number(done), format.number(total)))
        } else {
            MbBanner(kind: .warning, text: l10n.t("import-uploading-note"))
            MbButton(l10n.t("import-cancel-open"), variant: .danger) { cancelling = true }
        }
    }

    @ViewBuilder private var preview: some View {
        if let batch = model.batch {
            MbBanner(
                kind: .info,
                text: l10n.t(
                    "import-summary", format.number(batch.rowsReady ?? 0), format.number(batch.rowsNeedsReview ?? 0),
                    format.number(batch.rowsError ?? 0)
                )
            )
            MbViewTabs(views: rowViews(batch), selected: model.rowFilter) { filter in
                Task { await model.loadRows(filter: filter) }
            }
            VStack(spacing: 0) {
                ForEach(model.rows, id: \.rowNo) { row in rowView(row) }
            }
            MbDataFooter(
                shown: model.rows.count, total: rowViews(batch).first { $0.key == model.rowFilter }?.count ?? 0,
                more: model.nextRowsCursor != nil, loadingMore: model.busy
            ) { Task { await model.loadMoreRows() } }
            if (batch.rowsError ?? 0) + (batch.rowsNeedsReview ?? 0) > 0 {
                MbButton(l10n.t("import-left-out-download"), variant: .secondary, icon: "download", size: .wide) {
                    Task { leftOut = await model.leftOut() }
                }
                MbFieldMessage(text: l10n.t("import-left-out-note"))
            }
            MbButtonRow {
                MbButton(l10n.t("import-cancel-open"), variant: .danger, size: .wide) { cancelling = true }
                MbButton(l10n.t("import-confirm-open"), size: .wide) { confirming = true }
            }
        }
    }

    /// The preview's views with their counts, as on the web (046 T020).
    private func rowViews(_ batch: StudentSchemas.ImportBatch) -> [MbViewTab] {
        [
            MbViewTab(key: "needs_review", label: l10n.t("import-filter-review"), count: batch.rowsNeedsReview ?? 0),
            MbViewTab(key: "error", label: l10n.t("import-filter-error"), count: batch.rowsError ?? 0),
            MbViewTab(key: "ready", label: l10n.t("import-filter-ready"), count: batch.rowsReady ?? 0),
            MbViewTab(key: "all", label: l10n.t("import-filter-all"), count: batch.rowsReceived),
        ]
    }

    private func rowView(_ row: StudentSchemas.ImportRow) -> some View {
        let notes = row.issues.map(\.message).joined(separator: " · ")
        let statusKey = "import-row-status-" + row.status.rawValue.replacingOccurrences(of: "_", with: "-")
        return VStack(alignment: .leading, spacing: 0) {
            MbListRow(
                primary: "#\(format.number(row.rowNo)) \(row.studentName ?? "")", secondary: notes.isEmpty ? nil : notes,
                showDivider: row.status != .needsReview,
                trailing: { MbStatusChip(kind: .neutral, label: l10n.t(statusKey)) }
            )
            if row.status == .needsReview {
                MbChipFlowLayout {
                    MbButton(l10n.t("import-decision-create"), variant: row.decision == .create ? .primary : .secondary) {
                        Task { await model.decide(rowNo: row.rowNo, decision: "create") }
                    }
                    MbButton(l10n.t("import-decision-skip"), variant: row.decision == .skip ? .primary : .secondary) {
                        Task { await model.decide(rowNo: row.rowNo, decision: "skip") }
                    }
                }
                .padding(.horizontal, Tokens.Space.s4).padding(.bottom, Tokens.Space.s2)
                MbHairline(inset: Tokens.Space.s4)
            }
        }
    }

    @ViewBuilder private var applying: some View {
        MbBanner(kind: .info, text: l10n.t("import-applying-note"))
        if let batch = model.batch {
            Text(verbatim: l10n.t("import-progress-apply", format.number(batch.rowsApplied ?? 0), format.number(batch.rowsExpected)))
                .mbText(theme.type.body).foregroundStyle(theme.colors.fg)
        }
        MbButton(l10n.t("import-resume"), size: .wide, loading: model.busy) { Task { await model.applyRemainingChunks() } }
    }

    @ViewBuilder private var completed: some View {
        MbBanner(kind: .success, text: l10n.t("import-done-title"))
        if let batch = model.batch {
            MbDetails(rows: [
                MbDetailRow(label: l10n.t("import-count-students"), value: format.number(batch.studentsCreated ?? 0), ltrValue: true),
                MbDetailRow(label: l10n.t("import-count-guardians"), value: format.number(batch.guardiansCreated ?? 0), ltrValue: true),
                MbDetailRow(label: l10n.t("import-count-linked"), value: format.number(batch.guardiansLinked ?? 0), ltrValue: true),
                MbDetailRow(label: l10n.t("import-count-links"), value: format.number(batch.linksCreated ?? 0), ltrValue: true),
                MbDetailRow(label: l10n.t("import-count-skipped"), value: format.number(batch.rowsSkipped ?? 0), ltrValue: true),
                MbDetailRow(label: l10n.t("import-count-failed"), value: format.number(batch.rowsFailed ?? 0), ltrValue: true),
            ])
            if (batch.studentsCreated ?? 0) > 0 {
                MbButton(l10n.t("import-view-created"), icon: "users", size: .wide) { page.open(.Students, prefill: ["import": batch.batchId]) }
            }
            if (batch.guardiansCreated ?? 0) > 0 {
                MbBanner(
                    kind: .info, text: l10n.t("import-guardians-note"), actionLabel: l10n.t("import-guardians-verify"),
                    onAction: { page.open(.Guardians, prefill: ["view": "identity"]) }
                )
            }
            VStack(spacing: 0) {
                ForEach(model.rows, id: \.rowNo) { row in
                    let notes = row.issues.map(\.message).joined(separator: " · ")
                    MbListRow(
                        primary: "#\(format.number(row.rowNo)) \(row.studentName ?? "")", secondary: notes.isEmpty ? nil : notes,
                        onTap: row.studentId.map { id in { page.open(.StudentRecord, id: id) } }
                    )
                }
            }
            MbDataFooter(
                shown: model.rows.count, total: batch.rowsReceived, more: model.nextRowsCursor != nil, loadingMore: model.busy
            ) { Task { await model.loadMoreRows() } }
        }
    }
}

/// Previous and resumable imports (Android `ImportHistoryScreen`; 002 T086; FR-015).
struct ImportHistoryPage: View {
    let page: StudentPageContext
    @Environment(\.l10n) private var l10n

    var body: some View {
        RowsView(
            source: LiveQueueSource(api: page.app.api, membershipId: page.membershipId), path: "imports",
            printPath: "/student-imports/print", title: l10n.t("import-history-title"), emptyText: l10n.t("import-history-empty"),
            onOpen: { page.open(.Import, id: $0) }
        )
    }
}
