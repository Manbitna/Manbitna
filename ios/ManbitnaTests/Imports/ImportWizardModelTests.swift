import Foundation
import Testing
@testable import Manbitna

/// The import wizard model (002 T074; 017 US3): mapping, validation and chunked upload, against a
/// stand-in school.
@MainActor
struct ImportWizardModelTests {
    actor FakeSchool: StudentImportService {
        var created: [StudentSchemas.ImportBatchCreate] = []
        var chunks: [(index: Int, rows: Int)] = []
        var applyCalls = 0
        var failChunk: Int?
        var applyUntilCompleted = 3
        var history: [StudentSchemas.ImportBatch] = []

        func setFailChunk(_ index: Int?) { failChunk = index }
        func setHistory(_ batches: [StudentSchemas.ImportBatch]) { history = batches }

        private func batch(_ status: StudentSchemas.ImportStatus, expected: Int = 0, received: Int = 0) -> StudentSchemas.ImportBatch {
            .init(batchId: "b1", fileName: "roster.csv", status: status, rowsExpected: expected, rowsReceived: received)
        }

        func listImports() async throws(StudentFailure) -> [StudentSchemas.ImportBatch] { history }
        func createImport(_ body: StudentSchemas.ImportBatchCreate) async throws(StudentFailure) -> StudentSchemas.ImportBatch {
            created.append(body)
            return batch(.uploading, expected: body.rowsExpected)
        }
        func getImport(_ batchId: String) async throws(StudentFailure) -> StudentSchemas.ImportBatch { batch(.analysed) }
        func uploadChunk(batchId: String, index: Int, rows: [CanonicalImportRow]) async throws(StudentFailure) -> StudentSchemas.ImportBatch {
            if index == failChunk { throw StudentFailure(api: .transport(.offline)) }
            chunks.append((index, rows.count))
            return batch(.uploading, received: rows.count)
        }
        func analyseImport(_ batchId: String) async throws(StudentFailure) -> StudentSchemas.ImportBatch { batch(.analysed) }
        func listImportRows(batchId: String, filter: String, cursor: String?) async throws(StudentFailure) -> StudentSchemas.ImportRowPage {
            .init(items: [])
        }
        func decideImportRow(batchId: String, rowNo: Int, decision: String) async throws(StudentFailure) -> StudentSchemas.ImportBatch { batch(.analysed) }
        func confirmImport(batchId: String, skipErrors: Bool) async throws(StudentFailure) -> StudentSchemas.ImportBatch { batch(.applying) }
        func applyImportChunk(_ batchId: String) async throws(StudentFailure) -> StudentSchemas.ImportBatch {
            applyCalls += 1
            return batch(applyCalls >= applyUntilCompleted ? .completed : .applying)
        }
        func importLeftOut(_ batchId: String) async throws(StudentFailure) -> Data { Data("row,name,reason\n".utf8) }
        func cancelImport(_ batchId: String) async throws(StudentFailure) -> StudentSchemas.ImportBatch { batch(.cancelled) }
    }

    private static func csv(rows: Int, phone: Bool = true) -> Data {
        var text = "الاسم الكامل,تاريخ الميلاد,الجنس,اسم الولي,صلة القرابة,هاتف الولي\n"
        for n in 1...rows { text += "طالب \(n),2014-05-12,ذكر,ولي \(n),أم,+21355580\(1000 + n)\n" }
        return Data(text.utf8)
    }

    @Test func fileIsMappedFromItsHeadings() throws {
        let model = ImportWizardModel(service: FakeSchool(), withPhone: true)
        model.filePicked(name: "roster.csv", bytes: Self.csv(rows: 2))
        #expect(model.step == .mapping)
        #expect(model.column(of: "s.name_ar") == 0)
        #expect(model.column(of: "g1.phone") == 5)
        model.setColumnMapping(column: 3, target: "s.name_ar")
        #expect(model.column(of: "s.name_ar") == 3, "a field is claimed by one column only")
        #expect(model.mapping[0] == nil)
    }

    /// 002 FR-024: a group column is found by its header and sent with the pupil.
    @Test func aGroupColumnIsSentWithThePupil() {
        let mapping = ImportMapper.suggest(["الاسم", "القسم"])
        #expect(mapping[1] == "s.group")
        #expect(ImportWizardModel(service: FakeSchool(), withPhone: true).targets.contains("s.group"))
        let row = ImportMapper.toCanonicalRows([RawGridRow(rowNo: 2, cells: ["أمين", "الثالثة أ"])], mapping: mapping).first
        #expect(row?.student.group == "الثالثة أ")
    }

    @Test func phoneColumnIsDroppedWithoutContactVisibility() {
        let model = ImportWizardModel(service: FakeSchool(), withPhone: false)
        model.filePicked(name: "roster.csv", bytes: Self.csv(rows: 2))
        #expect(model.column(of: "g1.phone") == nil)
        #expect(!model.targets.contains("g1.phone"))
        model.setColumnMapping(column: 5, target: "g1.phone")
        #expect(model.column(of: "g1.phone") == nil)
    }

    @Test func unreadableAndTooLargeFilesAreRefused() {
        let model = ImportWizardModel(service: FakeSchool(), withPhone: true)
        model.filePicked(name: "empty.csv", bytes: Data())
        #expect(model.error == .unreadable)
        #expect(model.step == .pickFile)
        model.filePicked(name: "big.csv", bytes: Self.csv(rows: CsvReader.maxRows + 1))
        #expect(model.error == .tooLarge)
        #expect(model.step == .pickFile)
    }

    @Test func rowsGoUpInChunksOfFiftyThenAnalyse() async {
        let school = FakeSchool()
        let model = ImportWizardModel(service: school, withPhone: true)
        model.filePicked(name: "roster.csv", bytes: Self.csv(rows: 120))
        await model.uploadAndAnalyse()
        #expect(model.step == .preview)
        #expect(model.totalChunks == 3)
        #expect(model.chunksUploaded == 3)
        let chunks = await school.chunks
        #expect(chunks.map(\.index) == [0, 1, 2])
        #expect(chunks.map(\.rows) == [50, 50, 20])
        #expect(await school.created.first?.rowsExpected == 120)
        #expect(await school.created.first?.fileName == "roster.csv")
    }

    @Test func failedChunkReturnsToMappingWithTheError() async {
        let school = FakeSchool()
        await school.setFailChunk(1)
        let model = ImportWizardModel(service: school, withPhone: true)
        model.filePicked(name: "roster.csv", bytes: Self.csv(rows: 120))
        await model.uploadAndAnalyse()
        #expect(model.step == .mapping)
        #expect(model.chunksUploaded == 1)
        #expect(model.busy == false)
        guard case .failure(let failure) = model.error else { Issue.record("no error"); return }
        #expect(failure.api == .transport(.offline))
    }

    @Test func confirmAppliesChunksUntilTheBatchCompletes() async {
        let school = FakeSchool()
        let model = ImportWizardModel(service: school, withPhone: true)
        await model.resumeBatch("b1")
        #expect(model.step == .preview)
        await model.confirmAndApply(skipErrors: true)
        #expect(model.step == .completed)
        #expect(await school.applyCalls == 3)
        #expect(model.busy == false)
    }

    @Test func openBatchOfAnEarlierAttemptIsOfferedAndResumed() async {
        let school = FakeSchool()
        await school.setHistory([
            .init(batchId: "old", fileName: "done.csv", status: .completed, rowsExpected: 3, rowsReceived: 3),
            .init(batchId: "b1", fileName: "roster.csv", status: .analysed, rowsExpected: 3, rowsReceived: 3),
        ])
        let model = ImportWizardModel(service: school, withPhone: true)
        await model.loadOpenBatch()
        #expect(model.openBatch?.batchId == "b1")
        #expect(model.openBatch?.fileName == "roster.csv")
        #expect(model.step == .pickFile)
        await model.resumeBatch("b1")
        #expect(model.openBatch == nil)
        #expect(model.step == .preview)
        #expect(model.fileName == "roster.csv")
    }

    @Test func noOpenBatchWhenHistoryIsFinishedOrEmpty() async {
        let school = FakeSchool()
        let model = ImportWizardModel(service: school, withPhone: true)
        await model.loadOpenBatch()
        #expect(model.openBatch == nil)
        await school.setHistory([
            .init(batchId: "a", fileName: "a.csv", status: .completed, rowsExpected: 1, rowsReceived: 1),
            .init(batchId: "b", fileName: "b.csv", status: .cancelled, rowsExpected: 1, rowsReceived: 1),
        ])
        await model.loadOpenBatch()
        #expect(model.openBatch == nil)
    }
}
