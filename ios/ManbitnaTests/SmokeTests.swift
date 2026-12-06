import Foundation
import Testing
@testable import Manbitna

@Test func apiURLIsConfigured() {
    #expect(Bundle.main.object(forInfoDictionaryKey: "ManbitnaAPIURL") as? String != nil)
}
