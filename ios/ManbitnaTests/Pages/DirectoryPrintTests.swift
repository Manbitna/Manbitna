import Testing
@testable import Manbitna

@Suite struct DirectoryPrintTests {
    @Test func theNextBatchCursorIsReadFromTheDocument() {
        let html = #"<form><input type="hidden" name="q" value="a"><input type="hidden" name="cursor" value="abc&amp;d=="></form>"#
        #expect(DirectoryPrintModel.continuation(in: html) == "abc&d==")
    }

    @Test func aDocumentWithoutTheFieldHasNoNextBatch() {
        #expect(DirectoryPrintModel.continuation(in: "<table></table>") == nil)
    }
}
