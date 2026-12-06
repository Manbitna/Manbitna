import Foundation
import OpenAPIRuntime
import Workspace001

private typealias WS = Workspace001.Components.Schemas

/// The school's administration API (001): settings, branding catalog, logo and campuses, for one
/// membership. Failures are thrown as they come and become `APIError` in the model.
struct LiveSettingsService: SettingsService {
    let membershipId: String
    let client: Workspace001.Client

    init(api: API, membershipId: String) {
        self.membershipId = membershipId
        client = api.workspace
    }

    func catalog() async throws -> [SettingsData.Palette] {
        try await client.getBrandingCatalog().ok.body.json.palettes.map {
            .init(id: $0.id, offered: $0.status == .offered)
        }
    }

    func settings() async throws -> SettingsData.School {
        Self.map(try await client.getSchoolSettings(path: .init(membershipId: membershipId)).ok.body.json)
    }

    func campuses() async throws -> [SettingsData.Campus] {
        try await client.listCampuses(path: .init(membershipId: membershipId)).ok.body.json.map(Self.map)
    }

    func update(_ update: SettingsData.Update) async throws -> SettingsData.School {
        // `nil` must reach the school as an explicit JSON null: that is how a field is cleared.
        func nullable(_ value: String?) throws -> OpenAPIValueContainer {
            try OpenAPIValueContainer(unvalidatedValue: value)
        }
        let body = WS.SettingsUpdate(
            nameAr: update.nameAr,
            nameLatin: try nullable(update.nameLatin),
            paletteId: update.paletteId,
            timezone: update.timezone,
            currency: update.currency,
            weekendDays: update.weekendDays,
            digitSystem: .init(rawValue: update.digitSystem),
            monthNames: .init(rawValue: update.monthNames),
            calendarDisplay: .init(rawValue: update.calendarDisplay),
            attendanceMode: .init(rawValue: update.attendanceMode),
            phoneRegion: update.phoneRegion,
            defaultLanguage: .init(rawValue: update.defaultLanguage),
            enabledLanguages: update.enabledLanguages.compactMap { .init(rawValue: $0) },
            contactPhone: try nullable(update.contactPhone),
            contactEmail: try nullable(update.contactEmail),
            contactAddress: try nullable(update.contactAddress)
        )
        return Self.map(try await client.updateSchoolSettings(path: .init(membershipId: membershipId), body: .json(body)).ok.body.json)
    }

    func uploadLogo(_ data: Data, type: LogoType) async throws -> String? {
        let body = HTTPBody(data)
        let input: Operations.UploadSchoolLogo.Input.Body = switch type {
        case .png: .png(body)
        case .svg: .imageSvgXml(body)
        case .webp: .imageWebp(body)
        }
        return try await client.uploadSchoolLogo(path: .init(membershipId: membershipId), body: input).ok.body.json.logoUrl
    }

    func removeLogo() async throws -> String? {
        try await client.deleteSchoolLogo(path: .init(membershipId: membershipId)).ok.body.json.logoUrl
    }

    func createCampus(name: String) async throws -> SettingsData.Campus {
        Self.map(try await client.createCampus(path: .init(membershipId: membershipId), body: .json(.init(name: name))).created.body.json)
    }

    func archiveCampus(id: String, reason: String) async throws -> SettingsData.Campus {
        Self.map(try await client.archiveCampus(
            path: .init(membershipId: membershipId, campusId: id), body: .json(.init(reason: reason))
        ).ok.body.json)
    }

    private static func map(_ campus: WS.Campus) -> SettingsData.Campus {
        .init(id: campus.campusId, name: campus.name, archivedAt: campus.archivedAt)
    }

    private static func map(_ settings: WS.SchoolSettings) -> SettingsData.School {
        let identity = settings.value1, display = settings.value2, more = settings.value3
        return .init(
            nameAr: identity.nameAr, nameLatin: identity.nameLatin, logoUrl: identity.logoUrl, paletteId: identity.palette.id,
            timezone: display.timezone, currency: display.currency, weekendDays: display.weekendDays,
            digitSystem: display.digitSystem.rawValue, monthNames: display.monthNames.rawValue,
            calendarDisplay: display.calendarDisplay.rawValue, attendanceMode: more.attendanceMode.rawValue,
            phoneRegion: display.phoneRegion, defaultLanguage: (more.defaultLanguage?.rawValue ?? display.language.rawValue),
            enabledLanguages: more.enabledLanguages.map(\.rawValue), contactPhone: more.contactPhone ?? identity.contactPhone,
            contactEmail: more.contactEmail, contactAddress: more.contactAddress
        )
    }
}
