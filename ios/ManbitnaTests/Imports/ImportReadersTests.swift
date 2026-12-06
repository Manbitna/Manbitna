import Foundation
import Testing
@testable import Manbitna

/// Reader details beyond the golden file: delimiters, quoting, encodings, the ZIP container
/// (stored, deflate, damaged, encrypted) and the cell types of the first sheet.
struct ImportReadersTests {
    // MARK: CSV

    @Test func delimiterIsChosenFromTheHeaderLineAndTiesPreferComma() throws {
        #expect(try CsvReader.read(Data("a;b;c\n1;2;3".utf8)).rows[0].cells == ["1", "2", "3"])
        #expect(try CsvReader.read(Data("a\tb\tc\n1\t2\t3".utf8)).header == ["a", "b", "c"])
        #expect(try CsvReader.read(Data("a,b;c\n1,2;3".utf8)).header == ["a", "b;c"])
        #expect(try CsvReader.read(Data("only\nx".utf8)).header == ["only"])
    }

    @Test func crlfCrAndLfAreRowEndsAndTheLastRowNeedsNoNewline() throws {
        let parsed = try CsvReader.read(Data("h1,h2\r\na,b\rc,d\ne,f".utf8))
        #expect(parsed.rows.map(\.rowNo) == [2, 3, 4])
        #expect(parsed.rows.map(\.cells) == [["a", "b"], ["c", "d"], ["e", "f"]])
    }

    @Test func aQuoteOnlyOpensAFieldAtItsStart() throws {
        let parsed = try CsvReader.read(Data("h1,h2\nab\"c,\"x\"\"y\"\"\"\n".utf8))
        #expect(parsed.rows[0].cells == ["ab\"c", "x\"y\""])
    }

    @Test func cellsAreTrimmedIncludingNoBreakSpaces() throws {
        let parsed = try CsvReader.read(Data(" h1 ,\u{00A0}h2\u{00A0}\n\u{00A0} a ,b\n".utf8))
        #expect(parsed.header == ["h1", "h2"])
        #expect(parsed.rows[0].cells == ["a", "b"])
    }

    @Test func windows1256IsUsedWhenStrictUTF8Fails() throws {
        // "اسم" in Windows-1256: C7 D3 E3.
        let bytes = Data([0xC7, 0xD3, 0xE3, 0x0A, 0x78])
        let parsed = try CsvReader.read(bytes)
        #expect(parsed.header == ["اسم"])
        #expect(parsed.rows[0].cells == ["x"])
    }

    @Test func utf8WithABomKeepsTheFirstHeaderClean() throws {
        let parsed = try CsvReader.read(Data([0xEF, 0xBB, 0xBF] + Array("name,sex\nx,y".utf8)))
        #expect(parsed.header == ["name", "sex"])
    }

    @Test func importChecksMatchTheAndroidWizard() throws {
        #expect(throws: ImportReadError.empty) { try CsvReader.readForImport(Data("name,sex\n".utf8)) }
        #expect(ImportReadError.empty.code == "import_unreadable")

        let atLimit = "name\n" + String(repeating: "x\n", count: CsvReader.maxRows)
        #expect(try CsvReader.readForImport(Data(atLimit.utf8)).rows.count == CsvReader.maxRows)
        let overLimit = atLimit + "x\n"
        #expect(throws: ImportReadError.tooLarge) { try CsvReader.readForImport(Data(overLimit.utf8)) }
        #expect(ImportReadError.tooLarge.code == "import_too_large")

        let huge = Data(count: CsvReader.maxFileBytes + 1)
        #expect(throws: ImportReadError.tooLarge) { try CsvReader.readForImport(huge) }
    }

    @Test func mapperKeepsGuardianSlotsInOrderAndSkipsEmptyValues() {
        let rows = [RawGridRow(rowNo: 2, cells: ["Ali", "", "Mum", "0555", "Dad", ""])]
        let mapping = [0: "s.name_latin", 1: "s.sex", 2: "g2.name_latin", 3: "g2.phone", 4: "g1.name_latin", 5: "g1.phone"]
        let out = ImportMapper.toCanonicalRows(rows, mapping: mapping)
        #expect(out[0].student == CanonicalStudent(nameLatin: "Ali"))
        #expect(out[0].guardians.map(\.nameLatin) == ["Dad", "Mum"])
        #expect(out[0].guardians[0].phone == nil)
        #expect(out[0].guardians[1].phone == "0555")
    }

    @Test func mapperFoldsArabicIndicDigitsAndGuardianOrdinals() {
        let map = ImportMapper.suggest(["هاتف الولي ٢", "هاتف الولي الثالث", "هاتف", "بريد 3", "رقم التسجيل"])
        #expect(map[0] == "g2.phone")
        #expect(map[1] == "g3.phone")
        #expect(map[2] == "g1.phone")
        #expect(map[3] == "g3.email")
    }

    // MARK: ZIP container

    @Test func storedAndDeflatedEntriesAreRead() throws {
        let fixture = try Data(contentsOf: CanonicalRowsParityTests.fixtures.appendingPathComponent("roster-sample.xlsx"))
        let deflated = try ZipArchive(fixture)
        let workbook = try #require(try deflated.data(for: "xl/workbook.xml"))
        #expect(String(decoding: workbook, as: UTF8.self).contains("<sheet"))
        #expect(deflated.entries["xl/workbook.xml"]?.method == 8)

        let stored = try ZipArchive(TestZip.make([("a.txt", Data("hello".utf8)), ("dir/b.txt", Data())]))
        #expect(try stored.data(for: "a.txt") == Data("hello".utf8))
        #expect(try stored.data(for: "dir/b.txt") == Data())
        #expect(try stored.data(for: "missing") == nil)
    }

    @Test func aDamagedArchiveIsRefused() throws {
        let good = TestZip.make([("a.txt", Data("hello world".utf8))])

        var badCRC = good
        badCRC[badCRC.startIndex + 30 + 5] ^= 0xFF // a content byte
        let zip = try ZipArchive(badCRC)
        #expect(throws: ImportReadError.invalidArchive) { try zip.data(for: "a.txt") }

        #expect(throws: ImportReadError.invalidArchive) { try ZipArchive(good.prefix(good.count - 5)) }
        #expect(throws: ImportReadError.invalidArchive) { try ZipArchive(Data(repeating: 0x50, count: 100)) }
    }

    @Test func encryptedAndUnsupportedEntriesAreRefused() throws {
        #expect(throws: ImportReadError.unsupportedArchive) {
            try ZipArchive(TestZip.make([("a.txt", Data("x".utf8))], flags: 0x0001))
        }
        let bzip = try ZipArchive(TestZip.make([("a.txt", Data("x".utf8))], method: 12))
        #expect(throws: ImportReadError.unsupportedArchive) { try bzip.data(for: "a.txt") }
    }

    @Test func anEntryDeclaredHugeIsRefusedBeforeItIsInflated() throws {
        let zip = try ZipArchive(TestZip.make([("a.txt", Data("x".utf8))], declaredSize: UInt32(ZipArchive.maxEntryBytes + 1)))
        #expect(throws: ImportReadError.tooLarge) { try zip.data(for: "a.txt") }
    }

    // MARK: XLSX

    @Test func workbookPartsAreRequired() {
        #expect(throws: ImportReadError.missingPart("xl/workbook.xml")) {
            try XlsxReader.read(TestZip.make([("other.txt", Data("x".utf8))]))
        }
        #expect(throws: ImportReadError.missingPart("xl/_rels/workbook.xml.rels")) {
            try XlsxReader.read(TestZip.make([("xl/workbook.xml", Data("<workbook/>".utf8))]))
        }
        #expect(throws: ImportReadError.missingPart("sheet")) {
            try XlsxReader.read(TestZip.make([
                ("xl/workbook.xml", Data("<workbook><sheets/></workbook>".utf8)),
                ("xl/_rels/workbook.xml.rels", Data("<Relationships/>".utf8)),
            ]))
        }
    }

    @Test func aSheetWithNoTextIsEmpty() {
        #expect(throws: ImportReadError.empty) {
            try XlsxReader.read(TestZip.workbook(sheet: #"<worksheet><sheetData><row r="1"><c r="A1"/></row></sheetData></worksheet>"#))
        }
    }

    @Test func cellTypesColumnsAndDatesAreResolved() throws {
        let styles = """
        <styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
        <numFmts><numFmt numFmtId="164" formatCode="dd/mm/yyyy"/><numFmt numFmtId="165" formatCode="&quot;day&quot;0"/></numFmts>
        <cellXfs><xf numFmtId="0"/><xf numFmtId="14"/><xf numFmtId="164"/><xf numFmtId="165"/></cellXfs></styleSheet>
        """
        let strings = """
        <sst><si><t>Name</t></si><si><r><t>Ali </t></r><r><t>Jr</t></r><rPh><t>PHON</t></rPh></si><si><t>DOB</t></si></sst>
        """
        let sheet = """
        <worksheet><sheetData>
        <row r="1"><c r="A1" t="s"><v>0</v></c><c r="C1" t="s"><v>2</v></c><c r="D1" t="inlineStr"><is><t>Note</t></is></c></row>
        <row r="3"><c r="A3" t="s"><v>1</v></c><c r="B3"><v>7</v></c><c r="C3" s="1"><v>45000.75</v></c><c r="D3" t="inlineStr"><is><r><t>in</t></r><r><t>line</t></r><rPh><t>x</t></rPh></is></c><c r="AA3" t="str"><v>f</v></c></row>
        <row r="4"><c r="A4" s="2"><v>45000</v></c><c r="B4" s="3"><v>45000</v></c><c r="C4" t="e"><v>#N/A</v></c><c r="D4" t="s"><v>99</v></c></row>
        <row><c><v>1</v></c><c s="1"><v>25569</v></c></row>
        </sheetData></worksheet>
        """
        let parsed = try XlsxReader.read(TestZip.workbook(sheet: sheet, sharedStrings: strings, styles: styles))
        #expect(parsed.format == "xlsx")
        #expect(parsed.header == ["Name", "", "DOB", "Note"])
        #expect(parsed.rows.map(\.rowNo) == [3, 4, 4])
        #expect(Array(parsed.rows[0].cells.prefix(4)) == ["Ali Jr", "7", "2023-03-15", "inline"])
        #expect(parsed.rows[0].cells.count == 27)
        #expect(parsed.rows[0].cells[26] == "f")
        #expect(parsed.rows[1].cells == ["2023-03-15", "45000", "", ""])
        #expect(parsed.rows[2].cells == ["1", "1970-01-01"])
    }

    @Test func columnLettersBecomeIndices() {
        #expect(XlsxReader.columnIndex("A1") == 0)
        #expect(XlsxReader.columnIndex("Z9") == 25)
        #expect(XlsxReader.columnIndex("AA10") == 26)
        #expect(XlsxReader.columnIndex("ab2") == 27)
        #expect(XlsxReader.columnIndex("12") == 0)
    }

    @Test func excelSerialsBecomeCalendarDates() {
        #expect(XlsxReader.excelDate(serial: 25569) == "1970-01-01")
        #expect(XlsxReader.excelDate(serial: 1) == "1899-12-31")
        #expect(XlsxReader.excelDate(serial: 0.9) == "1899-12-30")
        #expect(XlsxReader.excelDate(serial: 36_526.99) == "2000-01-01")
        #expect(XlsxReader.excelDate(serial: 45_351) == "2024-02-29")
        #expect(XlsxReader.excelDate(serial: 2_958_465) == "9999-12-31")
        #expect(XlsxReader.excelDate(serial: 3_000_000) == nil)
        #expect(XlsxReader.excelDate(serial: .nan) == nil)
    }

    @Test func aColumnPastExcelsLimitIsTooLarge() {
        let sheet = #"<worksheet><sheetData><row r="1"><c r="ZZZZ1"><v>1</v></c></row></sheetData></worksheet>"#
        #expect(throws: ImportReadError.tooLarge) { try XlsxReader.read(TestZip.workbook(sheet: sheet)) }
    }

    @Test func aBrokenSheetIsRefused() {
        #expect(throws: ImportReadError.invalidXML) {
            try XlsxReader.read(TestZip.workbook(sheet: "<worksheet><sheetData><row></worksheet>"))
        }
    }
}

/// Builds small ZIPs with stored entries (the fixture covers deflate).
private enum TestZip {
    static func make(
        _ files: [(String, Data)],
        method: UInt16 = 0,
        flags: UInt16 = 0,
        declaredSize: UInt32? = nil
    ) -> Data {
        var body = Data()
        var directory = Data()
        for (name, content) in files {
            let nameBytes = Data(name.utf8)
            let crc = ZipArchive.crc32(content)
            let size = declaredSize ?? UInt32(content.count)
            let offset = UInt32(body.count)

            body.append(le32(0x0403_4B50)); body.append(le16(20)); body.append(le16(flags)); body.append(le16(method))
            body.append(le16(0)); body.append(le16(0)); body.append(le32(crc))
            body.append(le32(UInt32(content.count))); body.append(le32(size))
            body.append(le16(UInt16(nameBytes.count))); body.append(le16(0))
            body.append(nameBytes); body.append(content)

            directory.append(le32(0x0201_4B50)); directory.append(le16(20)); directory.append(le16(20))
            directory.append(le16(flags)); directory.append(le16(method)); directory.append(le16(0)); directory.append(le16(0))
            directory.append(le32(crc)); directory.append(le32(UInt32(content.count))); directory.append(le32(size))
            directory.append(le16(UInt16(nameBytes.count))); directory.append(le16(0)); directory.append(le16(0))
            directory.append(le16(0)); directory.append(le16(0)); directory.append(le32(0)); directory.append(le32(offset))
            directory.append(nameBytes)
        }
        var out = body
        let directoryOffset = UInt32(out.count)
        out.append(directory)
        out.append(le32(0x0605_4B50)); out.append(le16(0)); out.append(le16(0))
        out.append(le16(UInt16(files.count))); out.append(le16(UInt16(files.count)))
        out.append(le32(UInt32(directory.count))); out.append(le32(directoryOffset)); out.append(le16(0))
        return out
    }

    /// A one-sheet workbook whose sheet relationship carries a `/xl/`-absolute-style target.
    static func workbook(sheet: String, sharedStrings: String? = nil, styles: String? = nil) -> Data {
        var files: [(String, Data)] = [
            ("xl/workbook.xml", Data(#"<workbook xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="S" sheetId="1" r:id="rId9"/></sheets></workbook>"#.utf8)),
            ("xl/_rels/workbook.xml.rels", Data(#"<Relationships><Relationship Id="rId1" Target="worksheets/other.xml"/><Relationship Id="rId9" Target="/xl/worksheets/sheet1.xml"/></Relationships>"#.utf8)),
            ("xl/worksheets/sheet1.xml", Data(sheet.utf8)),
        ]
        if let sharedStrings { files.append(("xl/sharedStrings.xml", Data(sharedStrings.utf8))) }
        if let styles { files.append(("xl/styles.xml", Data(styles.utf8))) }
        return make(files)
    }

    private static func le16(_ value: UInt16) -> Data { Data([UInt8(value & 0xFF), UInt8(value >> 8)]) }
    private static func le32(_ value: UInt32) -> Data {
        Data([UInt8(value & 0xFF), UInt8((value >> 8) & 0xFF), UInt8((value >> 16) & 0xFF), UInt8(value >> 24)])
    }
}
