import Foundation
import Observation

enum ImportStep: Equatable, Sendable {
    case pickFile, mapping, uploading, preview, applying, completed, cancelled
}

/// What went wrong in the wizard: the file itself, or the school's answer.
enum ImportWizardError: Equatable, Sendable {
    case unreadable
    case tooLarge
    case failure(StudentFailure)

    func message(_ l10n: L10n) -> String {
        switch self {
        case .unreadable: l10n.t("import-error-unreadable")
        case .tooLarge: l10n.t("import-error-large")
        case .failure(let failure): failure.message(l10n)
        }
    }
}

/// State holder of the spreadsheet import wizard (Android `ImportWizardViewModel`; 002 T074, T086;
/// FR-013..FR-015): the file is read on the phone, its headers are matched to fields, the rows go up in
/// chunks of `CsvReader.chunkSize`, the school analyses them, the office decides the flagged rows, then
/// confirms and the school applies the batch chunk by chunk (resumable from any session).
@Observable @MainActor
final class ImportWizardModel {
    /// Android's guard on the apply loop: a chunk of rows each, never an endless loop.
    static let maxApplyCalls = 100

    private(set) var step = ImportStep.pickFile
    private(set) var fileName = ""
    private(set) var parsed: ParsedSpreadsheet?
    private(set) var mapping: [Int: String] = [:]
    var dateFormat = StudentSchemas.ImportBatchCreate.DateFormatPayload.auto
    let withPhone: Bool
    private(set) var chunksUploaded = 0
    private(set) var totalChunks = 0
    private(set) var batch: StudentSchemas.ImportBatch?
    private(set) var rows: [StudentSchemas.ImportRow] = []
    private(set) var rowFilter = "all"
    private(set) var nextRowsCursor: String?
    private(set) var busy = false
    private(set) var error: ImportWizardError?
    /// The batch of an earlier attempt that is still open (web import index: `open`); the school refuses a
    /// second import while it is, so the wizard offers to continue it instead of the file picker.
    private(set) var openBatch: StudentSchemas.ImportBatch?

    private let service: any StudentImportService

    init(service: any StudentImportService, withPhone: Bool) {
        self.service = service
        self.withPhone = withPhone
    }

    /// Fields a person can map, in the order of the form. The phone only for the permission that sees numbers.
    var targets: [String] {
        [
            "s.name_ar", "s.name_latin", "s.date_of_birth", "s.sex", "s.school_number", "s.group",
            "g1.name_ar", "g1.relationship",
        ] + (withPhone ? ["g1.phone"] : [])
    }

    private func allowed(_ target: String) -> Bool {
        withPhone || !target.hasSuffix(".phone")
    }

    // MARK: File

    func filePicked(name: String, bytes: Data) {
        let read: ParsedSpreadsheet
        do {
            read = try CsvReader.readForImport(bytes)
        } catch let problem as ImportReadError {
            error = problem == .tooLarge ? .tooLarge : .unreadable
            return
        } catch {
            self.error = .unreadable
            return
        }
        // The columns matched from their headings, except a phone column nobody may see.
        mapping = ImportMapper.suggest(read.header).filter { allowed($0.value) }
        parsed = read
        fileName = String(name.prefix(200))
        step = .mapping
        error = nil
    }

    func fileUnreadable() {
        error = .unreadable
    }

    /// Each field is claimed by at most one column; `nil` takes the field away from its column.
    func setColumnMapping(column: Int, target: String?) {
        guard let target, !target.isEmpty else {
            mapping.removeValue(forKey: column)
            return
        }
        guard allowed(target) else { return }
        mapping = mapping.filter { $0.value != target }
        mapping[column] = target
    }

    func column(of target: String) -> Int? {
        mapping.first { $0.value == target }?.key
    }

    // MARK: Upload and analyse

    func uploadAndAnalyse() async {
        guard let parsed else { return }
        let canonical = ImportMapper.toCanonicalRows(parsed.rows, mapping: mapping)
        let chunks = stride(from: 0, to: canonical.count, by: CsvReader.chunkSize).map {
            Array(canonical[$0..<min($0 + CsvReader.chunkSize, canonical.count)])
        }
        step = .uploading
        busy = true
        chunksUploaded = 0
        totalChunks = chunks.count
        error = nil

        var latest: StudentSchemas.ImportBatch
        do {
            latest = try await service.createImport(.init(
                fileName: fileName, sourceFormat: parsed.format == "xlsx" ? .xlsx : .csv, dateFormat: dateFormat,
                rowsExpected: canonical.count
            ))
        } catch {
            fail(error, back: .mapping)
            return
        }
        for (index, chunk) in chunks.enumerated() {
            do {
                latest = try await service.uploadChunk(batchId: latest.batchId, index: index, rows: chunk)
                batch = latest
                chunksUploaded = index + 1
            } catch {
                batch = latest
                fail(error, back: .mapping)
                return
            }
        }
        do {
            batch = try await service.analyseImport(latest.batchId)
            step = .preview
            busy = false
            await loadRows(filter: "all")
        } catch {
            fail(error, back: .mapping)
        }
    }

    private func fail(_ failure: StudentFailure, back step: ImportStep? = nil) {
        if let step { self.step = step }
        busy = false
        error = failure.cancelled ? nil : .failure(failure)
    }

    // MARK: Resume

    /// The first batch of the history that is uploading, analysed or applying. A failed history call leaves the
    /// wizard as it was: the school still refuses the import if one is open.
    func loadOpenBatch() async {
        guard let history = try? await service.listImports() else { return }
        openBatch = history.first { Self.isOpen($0.status) }
    }

    static func isOpen(_ status: StudentSchemas.ImportStatus) -> Bool {
        switch status {
        case .uploading, .analysed, .applying: true
        case .completed, .cancelled: false
        }
    }

    func resumeBatch(_ batchId: String) async {
        busy = true
        error = nil
        do {
            let found = try await service.getImport(batchId)
            openBatch = nil
            batch = found
            fileName = found.fileName
            step = switch found.status {
            case .analysed: .preview
            case .applying: .applying
            case .completed: .completed
            case .cancelled: .cancelled
            case .uploading: .uploading
            }
            busy = false
            if step == .preview || step == .completed { await loadRows(filter: rowFilter) }
        } catch {
            fail(error)
        }
    }

    // MARK: Preview

    func loadRows(filter: String? = nil, cursor: String? = nil) async {
        guard let batchId = batch?.batchId else { return }
        let wanted = filter ?? rowFilter
        rowFilter = wanted
        busy = true
        defer { busy = false }
        do {
            let page = try await service.listImportRows(batchId: batchId, filter: wanted, cursor: cursor)
            rows = cursor == nil ? page.items : rows + page.items
            nextRowsCursor = page.nextCursor
        } catch {
            fail(error)
        }
    }

    func loadMoreRows() async {
        guard let cursor = nextRowsCursor else { return }
        await loadRows(cursor: cursor)
    }

    /// The rows that will not be created, as a file to share; nil when refused, which the page says.
    func leftOut() async -> URL? {
        guard let batchId = batch?.batchId else { return nil }
        do {
            let csv = try await service.importLeftOut(batchId)
            let url = FileManager.default.temporaryDirectory.appendingPathComponent("import-left-out.csv")
            try? csv.write(to: url, options: [.atomic, .completeFileProtection])
            return url
        } catch {
            fail(error)
            return nil
        }
    }

    func decide(rowNo: Int, decision: String) async {
        guard let batchId = batch?.batchId else { return }
        do {
            batch = try await service.decideImportRow(batchId: batchId, rowNo: rowNo, decision: decision)
            if let value = StudentSchemas.ImportRow.DecisionPayload(rawValue: decision),
               let index = rows.firstIndex(where: { $0.rowNo == rowNo }) {
                rows[index].decision = value
            }
            error = nil
        } catch {
            fail(error)
        }
    }

    // MARK: Apply

    func confirmAndApply(skipErrors: Bool) async {
        guard let batchId = batch?.batchId else { return }
        TelemetryHub.current.action("import_apply")
        busy = true
        error = nil
        do {
            batch = try await service.confirmImport(batchId: batchId, skipErrors: skipErrors)
            step = .applying
            await applyRemainingChunks()
        } catch {
            fail(error)
        }
    }

    func applyRemainingChunks() async {
        guard let batchId = batch?.batchId else { return }
        busy = true
        step = .applying
        error = nil
        for _ in 0..<Self.maxApplyCalls {
            do {
                let applied = try await service.applyImportChunk(batchId)
                batch = applied
                if applied.status != .applying {
                    step = applied.status == .completed ? .completed : .preview
                    busy = false
                    // The created rows now carry the pupil's own name and page (FR-031).
                    if step == .completed { await loadRows(filter: "all") }
                    return
                }
            } catch {
                fail(error)
                return
            }
        }
        busy = false
    }

    func cancel() async {
        guard let batchId = batch?.batchId else { return }
        busy = true
        error = nil
        do {
            batch = try await service.cancelImport(batchId)
            step = .cancelled
            busy = false
        } catch {
            fail(error)
        }
    }
}
