import Foundation

/// Port of Android `admin/settings/SettingsChoices.kt`: what the school can choose from in its settings.
/// The school's own checks stay the authority; these lists only spare the person from typing a code.
enum SettingsChoices {
    /// The time zones a school can choose, as IANA names: the list `domain::settings::SUPPORTED_TIMEZONES`
    /// holds. The school refuses any other zone unless it is the one already set, which `withCurrent`
    /// always keeps on offer.
    static let offeredTimeZones = [
        "Africa/Algiers", "Africa/Cairo", "Africa/Casablanca", "Africa/Khartoum", "Africa/Nouakchott",
        "Africa/Tripoli", "Africa/Tunis", "America/New_York", "America/Toronto", "Asia/Amman",
        "Asia/Baghdad", "Asia/Bahrain", "Asia/Beirut", "Asia/Damascus", "Asia/Dubai", "Asia/Gaza",
        "Asia/Kuwait", "Asia/Muscat", "Asia/Qatar", "Asia/Riyadh", "Europe/Berlin", "Europe/Brussels",
        "Europe/Istanbul", "Europe/London", "Europe/Madrid", "Europe/Paris", "Europe/Rome",
    ]

    /// ISO 4217 currencies the phone knows. The school accepts any three capital letters, so none is held back.
    static func offeredCurrencies() -> [String] {
        unique(Locale.Currency.isoCurrencies.map(\.identifier).filter { isCapitals($0, length: 3) })
    }

    /// ISO 3166 regions the phone knows. The school accepts any two capital letters, so none is held back.
    static func offeredRegions() -> [String] {
        unique(Locale.Region.isoRegions.map(\.identifier).filter { isCapitals($0, length: 2) })
    }

    /// The offered codes, and the school's current one when it is not among them: it is never taken away.
    static func withCurrent(_ offered: [String], current: String) -> [String] {
        current.trimmingCharacters(in: .whitespaces).isEmpty || offered.contains(current) ? offered : [current] + offered
    }

    /// The palette ids to choose from: the offered ones, and the school's current palette when it has been
    /// retired (009 FR-010, 001 US2-5). Never arbitrary colours.
    static func selectablePaletteIds(offered: [String], current: String?) -> [String] {
        guard let current, !current.isEmpty else { return offered }
        return offered.contains(current) ? offered : [current] + offered
    }

    /// `UTC+01:00`, in the school's digits.
    static func utcOffsetLabel(_ zone: TimeZone, digits: SchoolDigits, at date: Date = Date()) -> String {
        let seconds = zone.secondsFromGMT(for: date)
        let sign = seconds < 0 ? "-" : "+"
        let minutes = abs(seconds) / 60
        return digits.format(String(format: "UTC%@%02d:%02d", sign, minutes / 60, minutes % 60))
    }

    /// A time zone as a person reads it: the IANA name with its offset (the name is what the school stores
    /// and what the web page lists), and the zone's name in the app language underneath. Both parts are
    /// isolated left to right so a mixed-direction line keeps its order.
    static func timeZoneOptions(
        current: String, language: String, digits: SchoolDigits, at date: Date = Date()
    ) -> [MbOption] {
        let locale = Locale(identifier: language)
        return withCurrent(offeredTimeZones, current: current).compactMap { id in
            guard let zone = TimeZone(identifier: id) else { return nil }
            return MbOption(
                id: id, label: "\u{2066}\(id) · \(utcOffsetLabel(zone, digits: digits, at: date))\u{2069}",
                detail: zone.localizedName(for: .generic, locale: locale)
            )
        }
    }

    /// A currency as "Algerian Dinar (DZD)" in the app language, sorted by that name.
    static func currencyOptions(current: String, language: String) -> [MbOption] {
        let locale = Locale(identifier: language)
        let options = withCurrent(offeredCurrencies(), current: current).map { code in
            let name = locale.localizedString(forCurrencyCode: code) ?? code
            return MbOption(id: code, label: "\(name) (\u{2066}\(code)\u{2069})")
        }
        return sortedByName(options, locale: locale)
    }

    /// A region as "Algeria (DZ)" in the app language, sorted by that name.
    static func regionOptions(current: String, language: String) -> [MbOption] {
        let locale = Locale(identifier: language)
        let options = withCurrent(offeredRegions(), current: current).map { code in
            let name = locale.localizedString(forRegionCode: code).flatMap { $0.isEmpty ? nil : $0 } ?? code
            return MbOption(id: code, label: "\(name) (\u{2066}\(code)\u{2069})")
        }
        return sortedByName(options, locale: locale)
    }

    /// The content type the school accepts for a logo (PNG, SVG or WebP), read from the file's first bytes;
    /// nil for any other image, which the screen converts to PNG first.
    static func logoContentType(of data: Data) -> LogoType? {
        let head = [UInt8](data.prefix(12))
        if head.starts(with: [0x89, 0x50, 0x4E, 0x47]) { return .png }
        if head.count >= 12, head.starts(with: Array("RIFF".utf8)), Array(head[8..<12]) == Array("WEBP".utf8) { return .webp }
        let text = String(decoding: data.prefix(512), as: UTF8.self)
        let trimmed = text.drop { $0.isWhitespace || $0 == "\u{FEFF}" }
        if trimmed.hasPrefix("<svg") || (trimmed.hasPrefix("<?xml") && text.contains("<svg")) { return .svg }
        return nil
    }

    private static func isCapitals(_ code: String, length: Int) -> Bool {
        code.count == length && code.allSatisfy { ("A"..."Z").contains($0) }
    }

    private static func unique(_ codes: [String]) -> [String] {
        var seen = Set<String>()
        return codes.filter { seen.insert($0).inserted }
    }

    private static func sortedByName(_ options: [MbOption], locale: Locale) -> [MbOption] {
        options.sorted { $0.label.compare($1.label, locale: locale) == .orderedAscending }
    }
}

/// The image types the school accepts for its logo.
enum LogoType: Sendable, Equatable {
    case png, svg, webp
}
