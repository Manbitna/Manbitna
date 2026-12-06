import Foundation
import Observation

/// What the settings and campuses pages read and write, as plain values (the generated 001 types stay in
/// `LiveSettingsService`).
enum SettingsData {
    struct Palette: Equatable, Sendable, Identifiable {
        var id: String
        var offered: Bool
    }

    struct School: Equatable, Sendable {
        var nameAr: String
        var nameLatin: String?
        var logoUrl: String?
        var paletteId: String
        var timezone: String
        var currency: String
        var weekendDays: [Int]
        var digitSystem: String
        var monthNames: String
        var calendarDisplay: String
        var attendanceMode: String
        var phoneRegion: String?
        var defaultLanguage: String
        var enabledLanguages: [String]
        var contactPhone: String?
        var contactEmail: String?
        var contactAddress: String?
    }

    struct Campus: Equatable, Sendable, Identifiable {
        var id: String
        var name: String
        var archivedAt: Date?
    }

    /// What `PATCH /admin/settings` sends: every field of the form, a cleared optional as an explicit null
    /// (`nil`), a blank palette left out.
    struct Update: Equatable, Sendable {
        var nameAr: String
        var nameLatin: String?
        var paletteId: String?
        var timezone: String
        var currency: String
        var weekendDays: [Int]
        var digitSystem: String
        var monthNames: String
        var calendarDisplay: String
        var attendanceMode: String
        var phoneRegion: String
        var defaultLanguage: String
        var enabledLanguages: [String]
        var contactPhone: String?
        var contactEmail: String?
        var contactAddress: String?
    }
}

/// The school's administration API (001), for one membership.
protocol SettingsService: Sendable {
    /// The palettes the catalog offers, in the catalog's order.
    func catalog() async throws -> [SettingsData.Palette]
    func settings() async throws -> SettingsData.School
    func campuses() async throws -> [SettingsData.Campus]
    func update(_ update: SettingsData.Update) async throws -> SettingsData.School
    /// Stores the logo; returns the new logo URL.
    func uploadLogo(_ data: Data, type: LogoType) async throws -> String?
    /// Removes the logo; returns the logo URL (nil).
    func removeLogo() async throws -> String?
    func createCampus(name: String) async throws -> SettingsData.Campus
    func archiveCampus(id: String, reason: String) async throws -> SettingsData.Campus
}

/// The form of the settings page: what the person is editing, started afresh from each saved or reloaded
/// school (Android keys its drafts on the settings).
struct SettingsDraft: Equatable, Sendable {
    var nameAr = ""
    var nameLatin = ""
    var paletteId = ""
    var timezone = ""
    var currency = ""
    var digitSystem = "latn"
    var monthNames = "maghreb"
    var calendarDisplay = "gregorian"
    var attendanceMode = "daily"
    var defaultLanguage = "ar"
    var enabledLanguages: Set<String> = ["ar"]
    var weekendDays: Set<Int> = [5, 6]
    var phoneRegion = "DZ"
    var contactPhone = ""
    var contactEmail = ""
    var contactAddress = ""

    init() {}

    init(_ school: SettingsData.School) {
        nameAr = school.nameAr
        nameLatin = school.nameLatin ?? ""
        paletteId = school.paletteId
        timezone = school.timezone
        currency = school.currency
        digitSystem = school.digitSystem
        monthNames = school.monthNames
        calendarDisplay = school.calendarDisplay
        attendanceMode = school.attendanceMode
        defaultLanguage = school.defaultLanguage
        enabledLanguages = Set(school.enabledLanguages)
        weekendDays = Set(school.weekendDays)
        phoneRegion = school.phoneRegion ?? "DZ"
        contactPhone = school.contactPhone ?? ""
        contactEmail = school.contactEmail ?? ""
        contactAddress = school.contactAddress ?? ""
    }

    /// What Save sends: trimmed, optional texts cleared when blank, the days and languages in a fixed order.
    var update: SettingsData.Update {
        .init(
            nameAr: nameAr.trimmed, nameLatin: nameLatin.trimmed.nilIfBlank,
            paletteId: paletteId.nilIfBlank, timezone: timezone.trimmed, currency: currency.trimmed,
            weekendDays: weekendDays.sorted(), digitSystem: digitSystem, monthNames: monthNames,
            calendarDisplay: calendarDisplay, attendanceMode: attendanceMode, phoneRegion: phoneRegion.trimmed,
            defaultLanguage: defaultLanguage, enabledLanguages: ["ar", "fr", "en"].filter(enabledLanguages.contains),
            contactPhone: contactPhone.trimmed.nilIfBlank, contactEmail: contactEmail.trimmed.nilIfBlank,
            contactAddress: contactAddress.trimmed.nilIfBlank
        )
    }
}

private extension String {
    var trimmed: String { trimmingCharacters(in: .whitespacesAndNewlines) }
    var nilIfBlank: String? { trimmed.isEmpty ? nil : trimmed }
}

/// Port of Android `SettingsViewModel`: the school's settings, branding catalog, logo and campuses. One
/// request at a time; a refusal is kept with the school's own sentence and per-field messages.
/// `onBrandingChanged` runs after a saved change of the settings or the logo, so the app looks at the
/// school again and applies its new palette (Android `onBrandingChanged = refreshContext`).
@Observable @MainActor
final class SettingsModel: Failing {
    enum Action: Equatable { case save, logo }
    enum Notice: Equatable { case saved, logoSaved, logoRemoved, campusAdded, campusArchived }

    var loading = false
    var failure: APIError?
    private(set) var settings: SettingsData.School?
    private(set) var palettes: [SettingsData.Palette] = []
    private(set) var campuses: [SettingsData.Campus] = []
    private(set) var notice: Notice?
    /// The school has answered the first read (so "no campuses" is not claimed before it did).
    private(set) var loaded = false
    /// Which action the outcome on screen belongs to, so it shows beside that action (015 FR-041).
    var lastAction: Action = .save

    @ObservationIgnored private let service: any SettingsService
    @ObservationIgnored private let onBrandingChanged: @MainActor () async -> Void

    init(service: any SettingsService, onBrandingChanged: @escaping @MainActor () async -> Void = {}) {
        self.service = service
        self.onBrandingChanged = onBrandingChanged
    }

    /// Catalog palettes available to choose from: the offered ones, plus the school's current palette when
    /// it has been retired (009 FR-010).
    var selectablePaletteIds: [String] {
        SettingsChoices.selectablePaletteIds(offered: palettes.filter(\.offered).map(\.id), current: settings?.paletteId)
    }

    func clearNotice() { notice = nil }

    func load() async {
        notice = nil
        let done = await attempt {
            let catalog = try await service.catalog()
            let school = try await service.settings()
            let list = try await service.campuses()
            palettes = catalog
            settings = school
            campuses = list
        }
        if done { loaded = true }
    }

    func save(_ update: SettingsData.Update) async {
        lastAction = .save
        notice = nil
        let saved = await attempt { settings = try await service.update(update) }
        guard saved else { return }
        notice = .saved
        await onBrandingChanged()
    }

    func uploadLogo(_ data: Data, type: LogoType) async {
        lastAction = .logo
        notice = nil
        let saved = await attempt { settings?.logoUrl = try await service.uploadLogo(data, type: type) }
        guard saved else { return }
        notice = .logoSaved
        await onBrandingChanged()
    }

    func removeLogo() async {
        lastAction = .logo
        notice = nil
        let removed = await attempt { settings?.logoUrl = try await service.removeLogo() }
        guard removed else { return }
        notice = .logoRemoved
        await onBrandingChanged()
    }

    /// The new campus goes first. Returns whether the school added it, so the field can be emptied.
    @discardableResult
    func addCampus(name: String) async -> Bool {
        notice = nil
        let added = await attempt {
            let created = try await service.createCampus(name: name.trimmingCharacters(in: .whitespacesAndNewlines))
            campuses.insert(created, at: 0)
        }
        if added { notice = .campusAdded }
        return added
    }

    func archiveCampus(id: String, reason: String) async {
        notice = nil
        let archived = await attempt {
            let result = try await service.archiveCampus(id: id, reason: reason.trimmingCharacters(in: .whitespacesAndNewlines))
            campuses = campuses.map { $0.id == result.id ? result : $0 }
        }
        if archived { notice = .campusArchived }
    }
}
