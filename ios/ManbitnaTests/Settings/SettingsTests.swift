import Foundation
import Testing
@testable import Manbitna

private let testSchool = SettingsData.School(
    nameAr: "مدرسة السدر", nameLatin: "Sidr", logoUrl: "https://logo/0.png", paletteId: "sidr",
    timezone: "Africa/Algiers", currency: "DZD", weekendDays: [5, 6], digitSystem: "latn", monthNames: "maghreb",
    calendarDisplay: "gregorian", attendanceMode: "daily", phoneRegion: "DZ", defaultLanguage: "ar",
    enabledLanguages: ["ar", "fr"], contactPhone: nil, contactEmail: "", contactAddress: nil
    )

/// Settings and campuses (P17; 001 US2, FR-002 to FR-004): the choices offered, what Save sends and what
/// the model keeps after each outcome.
@MainActor
struct SettingsTests {
    @MainActor private final class Counter { var count = 0 }

    private final class Script: SettingsService, @unchecked Sendable {
        private let lock = NSLock()
        private var _updates: [SettingsData.Update] = []
        private var _failure: APIError?
        var school: SettingsData.School

        init(school: SettingsData.School = testSchool) { self.school = school }

        var updates: [SettingsData.Update] { lock.withLock { _updates } }
        func fail(with error: APIError?) { lock.withLock { _failure = error } }

        private func check() throws { if let error = lock.withLock({ _failure }) { throw error } }

        func catalog() async throws -> [SettingsData.Palette] {
            try check()
            return [.init(id: "sidr", offered: true), .init(id: "nour", offered: true)]
        }

        func settings() async throws -> SettingsData.School { try check(); return school }
        func campuses() async throws -> [SettingsData.Campus] {
            try check()
            return [.init(id: "c1", name: "Main", archivedAt: nil)]
        }

        func update(_ update: SettingsData.Update) async throws -> SettingsData.School {
            try check()
            lock.withLock { _updates.append(update) }
            var saved = school
            saved.nameAr = update.nameAr
            saved.paletteId = update.paletteId ?? saved.paletteId
            return saved
        }

        func uploadLogo(_ data: Data, type: LogoType) async throws -> String? { try check(); return "https://logo/1.png" }
        func removeLogo() async throws -> String? { try check(); return nil }
        func createCampus(name: String) async throws -> SettingsData.Campus {
            try check()
            return .init(id: "c2", name: name, archivedAt: nil)
        }

        func archiveCampus(id: String, reason: String) async throws -> SettingsData.Campus {
            try check()
            return .init(id: id, name: "Main", archivedAt: Date(timeIntervalSince1970: 0))
        }
    }

    // MARK: Choices

    @Test func schoolsCurrentValueIsNeverTakenAway() {
        #expect(SettingsChoices.withCurrent(["DZ", "FR"], current: "ZZ") == ["ZZ", "DZ", "FR"])
        #expect(SettingsChoices.withCurrent(["DZ", "FR"], current: "FR") == ["DZ", "FR"])
        #expect(SettingsChoices.withCurrent(["DZ"], current: " ") == ["DZ"])
        let zones = SettingsChoices.timeZoneOptions(current: "Pacific/Auckland", language: "en", digits: SchoolDigits())
        #expect(zones.first?.id == "Pacific/Auckland")
        #expect(zones.count == SettingsChoices.offeredTimeZones.count + 1)
    }

    @Test func retiredPaletteStaysSelectableForItsSchool() {
        #expect(SettingsChoices.selectablePaletteIds(offered: ["a", "b"], current: "b") == ["a", "b"])
        #expect(SettingsChoices.selectablePaletteIds(offered: ["a", "b"], current: "old") == ["old", "a", "b"])
        #expect(SettingsChoices.selectablePaletteIds(offered: ["a"], current: nil) == ["a"])
    }

    @Test func offsetAndNamesFollowTheSchoolsDigitsAndLanguage() throws {
        let zone = try #require(TimeZone(identifier: "Africa/Algiers"))
        let winter = Date(timeIntervalSince1970: 1_767_225_600)
        #expect(SettingsChoices.utcOffsetLabel(zone, digits: SchoolDigits(), at: winter) == "UTC+01:00")
        #expect(SettingsChoices.utcOffsetLabel(zone, digits: SchoolDigits(arabicIndic: true), at: winter) == "UTC+٠١:٠٠")
        let option = try #require(SettingsChoices.timeZoneOptions(current: "", language: "en", digits: SchoolDigits()).first { $0.id == "Africa/Algiers" })
        #expect(option.label.contains("Africa/Algiers") && option.label.hasPrefix("\u{2066}"))
        #expect(option.detail?.isEmpty == false)
        let currencies = SettingsChoices.currencyOptions(current: "DZD", language: "en")
        #expect(currencies.contains { $0.id == "DZD" && $0.label.contains("Algerian") })
        let regions = SettingsChoices.regionOptions(current: "DZ", language: "en")
        #expect(regions.contains { $0.id == "DZ" && $0.label.contains("Algeria") })
        #expect(regions.allSatisfy { $0.id.count == 2 })
    }

    @Test func logoTypeIsReadFromTheFile() {
        #expect(SettingsChoices.logoContentType(of: Data([0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A])) == .png)
        #expect(SettingsChoices.logoContentType(of: Data("RIFF\u{0}\u{0}\u{0}\u{0}WEBPVP8 ".utf8)) == .webp)
        #expect(SettingsChoices.logoContentType(of: Data("  <svg xmlns=\"x\"/>".utf8)) == .svg)
        #expect(SettingsChoices.logoContentType(of: Data("<?xml version=\"1.0\"?><svg/>".utf8)) == .svg)
        #expect(SettingsChoices.logoContentType(of: Data([0xFF, 0xD8, 0xFF, 0xE0])) == nil)
    }

    // MARK: Draft

    @Test func saveSendsTrimmedFieldsAndClearsBlankOptionals() {
        var draft = SettingsDraft(testSchool)
        draft.nameAr = "  مدرسة النور "
        draft.nameLatin = "   "
        draft.contactEmail = " a@b.dz "
        draft.paletteId = ""
        draft.weekendDays = [6, 5]
        draft.enabledLanguages = ["en", "ar"]
        let update = draft.update
        #expect(update.nameAr == "مدرسة النور")
        #expect(update.nameLatin == nil)
        #expect(update.contactPhone == nil)
        #expect(update.contactEmail == "a@b.dz")
        #expect(update.paletteId == nil)
        #expect(update.weekendDays == [5, 6])
        #expect(update.enabledLanguages == ["ar", "en"])
        #expect(update.phoneRegion == "DZ")
    }

    /// 015 FR-042: the page starts its draft afresh when this value changes, so a logo or a refusal must not change it.
    @Test func aLogoChangeOrARefusedSaveKeepsTheDraft() async {
        let service = Script()
        let model = SettingsModel(service: service)
        await model.load()
        let before = model.settings.map { SettingsDraft($0) }
        await model.uploadLogo(Data(), type: .png)
        #expect(model.settings?.logoUrl == "https://logo/1.png")
        #expect(model.settings.map { SettingsDraft($0) } == before)
        await model.removeLogo()
        #expect(model.settings?.logoUrl == nil)
        #expect(model.settings.map { SettingsDraft($0) } == before)
        service.fail(with: .transport(.offline))
        await model.save(SettingsDraft(testSchool).update)
        #expect(model.failure != nil && model.settings.map { SettingsDraft($0) } == before)
    }

    // MARK: Model

    @Test func savingKeepsTheSchoolAndAsksTheAppToLookAgain() async {
        let refreshed = Counter()
        let service = Script()
        let model = SettingsModel(service: service) { refreshed.count += 1 }
        await model.load()
        #expect(model.loaded && model.selectablePaletteIds == ["sidr", "nour"])
        var update = SettingsDraft(testSchool).update
        update.nameAr = "جديد"
        await model.save(update)
        #expect(model.settings?.nameAr == "جديد")
        #expect(model.notice == .saved && model.failure == nil && model.lastAction == .save)
        #expect(refreshed.count == 1 && service.updates.count == 1)
    }

    @Test func refusedSaveKeepsTheFormAndDoesNotRefreshTheApp() async {
        let refreshed = Counter()
        let service = Script()
        let model = SettingsModel(service: service) { refreshed.count += 1 }
        await model.load()
        let problem = APIProblem(status: 422, code: "validation_failed", title: "Check the form", errors: ["timezone": "Unknown"])
        service.fail(with: .problem(problem))
        await model.save(SettingsDraft(testSchool).update)
        #expect(model.fieldErrors == ["timezone": "Unknown"])
        #expect(model.notice == nil && refreshed.count == 0)
        #expect(model.settings == testSchool)
    }

    @Test func logoChangesUpdateTheLogoAndRefresh() async {
        let refreshed = Counter()
        let model = SettingsModel(service: Script()) { refreshed.count += 1 }
        await model.load()
        await model.uploadLogo(Data([1]), type: .png)
        #expect(model.settings?.logoUrl == "https://logo/1.png" && model.notice == .logoSaved && model.lastAction == .logo)
        await model.removeLogo()
        #expect(model.settings?.logoUrl == nil && model.notice == .logoRemoved)
        #expect(refreshed.count == 2)
    }

    @Test func failedLoadShowsNoFormAndAllowsRetry() async {
        let service = Script()
        service.fail(with: .transport(.offline))
        let model = SettingsModel(service: service)
        await model.load()
        #expect(model.settings == nil && model.failure != nil && !model.loaded)
        service.fail(with: nil)
        await model.load()
        #expect(model.settings != nil && model.failure == nil && model.loaded)
    }

    @Test func newCampusGoesFirstAndArchivedOneStaysListed() async {
        let model = SettingsModel(service: Script())
        await model.load()
        #expect(await model.addCampus(name: "  North ") )
        #expect(model.campuses.map(\.name) == ["North", "Main"] && model.notice == .campusAdded)
        await model.archiveCampus(id: "c1", reason: " moved ")
        #expect(model.campuses.map(\.id) == ["c2", "c1"])
        #expect(model.campuses.last?.archivedAt != nil && model.notice == .campusArchived)
    }
}
