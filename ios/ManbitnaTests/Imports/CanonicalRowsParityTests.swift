import Foundation
import Testing
@testable import Manbitna

/// Parser parity suite (002 T072, research R15; 017 research R12): every file of
/// `tools/seed/fixtures/roster-sample*` goes through `CsvReader` / `XlsxReader` and `ImportMapper` and must
/// give exactly the rows of `roster-sample.canonical.json`, the golden file that Playwright
/// (`tests/e2e/students/import-parser.spec.ts`) and Android (`CanonicalRowsParityTest.kt`) check too.
/// The fixtures are read from the repository at test time (the simulator can read the host disk).
struct CanonicalRowsParityTests {
    private struct Golden: Decodable {
        let header: [String]
        let mapping: [String: String]
        let rows: [CanonicalImportRow]
    }

    static let fixtures: URL = URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent() // Imports
        .deletingLastPathComponent() // ManbitnaTests
        .deletingLastPathComponent() // ios
        .deletingLastPathComponent() // repository
        .appendingPathComponent("tools/seed/fixtures", isDirectory: true)

    private static func golden() throws -> Golden {
        let data = try Data(contentsOf: fixtures.appendingPathComponent("roster-sample.canonical.json"))
        return try JSONDecoder().decode(Golden.self, from: data)
    }

    @Test(arguments: [
        ("roster-sample.csv", "csv"),
        ("roster-sample-semicolon.csv", "csv"),
        ("roster-sample-windows-1256.csv", "csv"),
        ("roster-sample.xlsx", "xlsx"),
    ])
    func sampleFileMatchesCanonicalGoldenJson(name: String, format: String) throws {
        let expected = try Self.golden()
        let bytes = try Data(contentsOf: Self.fixtures.appendingPathComponent(name))

        let parsed = try CsvReader.readAuto(bytes)
        #expect(parsed.format == format, "\(name) format")
        #expect(parsed.header == expected.header, "\(name) header")

        let suggested = ImportMapper.suggest(parsed.header)
        let expectedMapping = Dictionary(uniqueKeysWithValues: expected.mapping.map { (Int($0.key)!, $0.value) })
        #expect(suggested == expectedMapping, "\(name) suggested mapping")

        let canonical = ImportMapper.toCanonicalRows(parsed.rows, mapping: suggested)
        #expect(canonical == expected.rows, "\(name) canonical rows")
        #expect(canonical.count == 12)
    }

    @Test func theSampleFilesAreFoundWhereTheOtherPlatformsReadThem() {
        for name in ["roster-sample.csv", "roster-sample-semicolon.csv", "roster-sample-windows-1256.csv",
                     "roster-sample.xlsx", "roster-sample.canonical.json"] {
            #expect(FileManager.default.fileExists(atPath: Self.fixtures.appendingPathComponent(name).path), "\(name)")
        }
    }

    @Test func headerSuggestionsMatchFrenchAndEnglishAndClaimEachFieldOnce() {
        let map = ImportMapper.suggest(
            ["Nom élève", "Date de naissance", "Sexe", "Nom parent 1", "Téléphone 1", "Guardian 2 name", "Phone 2", "Name"]
        )
        #expect(map[0] == "s.name_latin")
        #expect(map[1] == "s.date_of_birth")
        #expect(map[2] == "s.sex")
        #expect(map[3] == "g1.name_latin")
        #expect(map[4] == "g1.phone")
        #expect(map[5] == "g2.name_latin")
        #expect(map[6] == "g2.phone")
        // A second student Latin name must not overwrite the first claim.
        #expect(map[7] == nil)
    }

    @Test func playwrightHeaderCaseGivesTheSameMapping() throws {
        let csv = "Nom de l'élève,Date de naissance,Sexe,Matricule,Téléphone du père,Parent 2 name,Phone 2,Email\nx,y,z,1,2,3,4,5\n"
        let parsed = try CsvReader.read(Data(csv.utf8))
        #expect(ImportMapper.suggest(parsed.header) == [
            0: "s.name_latin", 1: "s.date_of_birth", 2: "s.sex", 3: "s.school_number",
            4: "g1.phone", 5: "g2.name_latin", 6: "g2.phone", 7: "g1.email",
        ])
    }

    @Test func csvHandlesBomQuotedFieldsTabsAndBlankRows() throws {
        let text = "\u{FEFF}Name\tDOB\tPhone\r\n\"Ali, \"\"Jr\"\"\"\t2015-01-01\t0555112233\r\n\t\t\r\n\"Sara\nB\"\t2016-02-02\t0555445566"
        let parsed = try CsvReader.read(Data(text.utf8))
        #expect(parsed.header == ["Name", "DOB", "Phone"])
        #expect(parsed.rows.count == 2)
        #expect(parsed.rows[0].rowNo == 2)
        #expect(parsed.rows[0].cells == ["Ali, \"Jr\"", "2015-01-01", "0555112233"])
        #expect(parsed.rows[1].rowNo == 4)
        #expect(parsed.rows[1].cells == ["Sara\nB", "2016-02-02", "0555445566"])
    }

    @Test func playwrightTabCaseGivesCanonicalRowsWithRowNumbers() throws {
        let csv = "\u{FEFF}name\tdob\tsex\r\n\"Ali, the \"\"first\"\"\nline\"\t2014-01-02\tmale\r\n\r\nSami\t2015-03-04\tmale\r\n"
        let parsed = try CsvReader.read(Data(csv.utf8))
        let mapping = ImportMapper.suggest(parsed.header)
        #expect(mapping == [0: "s.name_latin", 1: "s.date_of_birth", 2: "s.sex"])
        let rows = ImportMapper.toCanonicalRows(parsed.rows, mapping: mapping)
        #expect(rows == [
            CanonicalImportRow(
                rowNo: 2,
                student: CanonicalStudent(nameLatin: "Ali, the \"first\"\nline", dateOfBirth: "2014-01-02", sex: "male"),
                guardians: []
            ),
            CanonicalImportRow(
                rowNo: 4,
                student: CanonicalStudent(nameLatin: "Sami", dateOfBirth: "2015-03-04", sex: "male"),
                guardians: []
            ),
        ])
    }

    @Test func emptyAndInvalidFilesThrow() {
        #expect(throws: ImportReadError.empty) { try CsvReader.read(Data("   \n  ".utf8)) }
        #expect(throws: ImportReadError.empty) { try CsvReader.read(Data()) }
        #expect(throws: ImportReadError.invalidArchive) { try XlsxReader.read(Data([0x50, 0x4B, 0, 0])) }
        #expect(throws: ImportReadError.invalidArchive) {
            try CsvReader.readAuto(Data("PK\u{3}\u{4} not really a zip".utf8))
        }
    }
}
