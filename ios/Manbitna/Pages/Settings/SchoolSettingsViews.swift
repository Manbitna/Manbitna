import PhotosUI
import SwiftUI

/// P17 Settings. Port of Android `SchoolSettingsScreen`: identity, appearance (catalog palettes with a live
/// preview, the logo), calendar and digits, languages, attendance and contacts, then Save. Every field is
/// sent; the school checks it and answers a refusal with its own per-field sentences.
struct SettingsView: View {
    @State private var model: SettingsModel
    @State private var draft = SettingsDraft()
    @State private var lists = SettingsChoiceLists()
    @State private var pickingLogo = false
    @State private var photo: PhotosPickerItem?
    let personName: String

    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme
    @Environment(\.schoolDigits) private var digits

    init(model: SettingsModel, personName: String) {
        _model = State(initialValue: model)
        self.personName = personName
    }

    /// The fields that show their own refusal beside the control, so the outcome above Save does not repeat them.
    private static let fieldsShownInPlace: Set<String> = [
        "name_ar", "name_latin", "timezone", "currency", "phone_region", "weekend_days",
        "contact_phone", "contact_email", "contact_address",
    ]

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                if let school = model.settings {
                    form(school)
                        // The saved answer fills the form again: nothing is typed while it is on its way (015 FR-042).
                        .disabled(model.loading && model.lastAction == .save)
                } else if model.loading || model.failure == nil {
                    MbSkeleton(rows: 4)
                } else {
                    SettingsOutcome(model: model, ignoring: [], retry: { Task { await model.load() } })
                }
            }
            .padding(.horizontal, Tokens.Space.s4)
            .padding(.vertical, Tokens.Space.s3)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .background(theme.colors.bg)
        .scrollDismissesKeyboard(.interactively)
        // A form: no pull, which would replace what is being typed (FR-037).
        .mbLoad(owner: model, refreshable: false) { await model.load(); return model.failure == nil }
        // A saved or reloaded school starts the draft afresh; the logo is no part of it, so a new one keeps it (015 FR-042).
        .onChange(of: model.settings.map { SettingsDraft($0) }) { _, saved in if let saved { draft = saved } }
        .task(id: SettingsChoiceLists.Key(model.settings, language: l10n.language.rawValue, digits: digits)) {
            lists = SettingsChoiceLists(model.settings, language: l10n.language.rawValue, digits: digits)
        }
        .photosPicker(isPresented: $pickingLogo, selection: $photo, matching: .images)
        .onChange(of: photo) { _, item in
            guard let item else { return }
            photo = nil
            Task { await upload(item) }
        }
    }

    @ViewBuilder private func form(_ school: SettingsData.School) -> some View {
        let errors = model.fieldErrors
        SettingsCard(title: l10n.t("settings-section-identity")) {
            MbTextField(label: l10n.t("setting-name-ar"), text: $draft.nameAr, error: errors["name_ar"])
            MbTextField(label: l10n.t("setting-name-latin"), text: $draft.nameLatin, kind: .ltr, error: errors["name_latin"])
        }
        SettingsCard(title: l10n.t("settings-section-branding")) { branding }
        SettingsCard(title: l10n.t("settings-section-calendar")) { calendar(errors) }
        SettingsCard(title: l10n.t("settings-section-languages")) { languages }
        SettingsCard(title: l10n.t("settings-section-attendance")) {
            MbRadioGroup(
                legend: l10n.t("setting-attendance-mode"),
                options: [
                    MbOption(id: "daily", label: l10n.t("attendance-daily")),
                    MbOption(id: "per_session", label: l10n.t("attendance-per-session")),
                ],
                selectedId: draft.attendanceMode
            ) { draft.attendanceMode = $0 }
        }
        SettingsCard(title: l10n.t("settings-section-contacts")) {
            MbTextField(label: l10n.t("setting-contact-phone"), text: $draft.contactPhone, kind: .ltr, error: errors["contact_phone"])
            MbTextField(label: l10n.t("setting-contact-email"), text: $draft.contactEmail, kind: .ltr, error: errors["contact_email"])
            MbTextArea(label: l10n.t("setting-contact-address"), text: $draft.contactAddress, error: errors["contact_address"])
        }
        // The outcome of the save sits right above the button that caused it (015 FR-041).
        if model.lastAction == .save { SettingsOutcome(model: model, ignoring: Self.fieldsShownInPlace) }
        MbButton(l10n.t("action-save"), size: .wide, loading: model.loading, enabled: !model.loading) {
            Task { await model.save(draft.update) }
        }
    }

    private var branding: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            SettingsHint(l10n.t("setting-palette-hint"))
            MbBrandingPicker(
                selectedPaletteId: draft.paletteId,
                palettes: model.selectablePaletteIds.compactMap { Tokens.palette($0) },
                schoolName: draft.nameAr.isEmpty ? (draft.nameLatin) : draft.nameAr,
                roleAndPerson: personName,
                onSelectPalette: { draft.paletteId = $0 }
            )
            VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                Text(verbatim: l10n.t("setting-logo")).mbText(theme.type.caption).foregroundStyle(theme.colors.fg)
                // The sentence opens with a Latin word: the mark keeps the language's direction.
                SettingsHint((l10n.language == .ar ? "\u{200F}" : "") + l10n.t("setting-logo-hint"))
                HStack(spacing: Tokens.Space.s2) {
                    MbButton(l10n.t("logo-choose"), variant: .secondary, icon: "upload", enabled: !model.loading) {
                        pickingLogo = true
                    }
                    if model.settings?.logoUrl != nil {
                        MbButton(l10n.t("logo-remove"), variant: .quiet, enabled: !model.loading) {
                            Task { await model.removeLogo() }
                        }
                    }
                }
                // The outcome of a logo change is shown with the logo controls.
                if model.lastAction == .logo { SettingsOutcome(model: model, ignoring: []) }
            }
        }
    }

    @ViewBuilder private func calendar(_ errors: [String: String]) -> some View {
        MbSelect(
            label: l10n.t("setting-timezone"), options: lists.zones, selectedId: draft.timezone.isEmpty ? nil : draft.timezone,
            error: errors["timezone"]
        ) { draft.timezone = $0 }
        MbSelect(
            label: l10n.t("setting-currency"), options: lists.currencies, selectedId: draft.currency.isEmpty ? nil : draft.currency,
            error: errors["currency"]
        ) { draft.currency = $0 }
        MbSelect(
            label: l10n.t("setting-phone-region"), options: lists.regions, selectedId: draft.phoneRegion.isEmpty ? nil : draft.phoneRegion,
            error: errors["phone_region"]
        ) { draft.phoneRegion = $0 }
        VStack(alignment: .leading, spacing: Tokens.Space.s1) {
            Text(verbatim: l10n.t("setting-weekend-days")).mbText(theme.type.caption).foregroundStyle(theme.colors.fg)
                .accessibilityAddTraits(.isHeader)
            ForEach(Array(settingsWeekdays), id: \.self) { day in
                MbCheckbox(label: l10n.t(weekdayKey(day)), isOn: toggle(day, in: \.weekendDays))
            }
            if let error = errors["weekend_days"] { MbFieldMessage(text: error, isError: true) }
        }
        MbRadioGroup(
            legend: l10n.t("setting-digit-system"),
            options: [MbOption(id: "latn", label: l10n.t("digit-latn")), MbOption(id: "arab", label: l10n.t("digit-arab"))],
            selectedId: draft.digitSystem
        ) { draft.digitSystem = $0 }
        MbRadioGroup(
            legend: l10n.t("setting-month-names"),
            options: [
                MbOption(id: "maghreb", label: l10n.t("month-names-maghreb")),
                MbOption(id: "mashreq", label: l10n.t("month-names-mashreq")),
                MbOption(id: "egyptian", label: l10n.t("month-names-egyptian")),
            ],
            selectedId: draft.monthNames
        ) { draft.monthNames = $0 }
        MbRadioGroup(
            legend: l10n.t("setting-calendar-display"),
            options: [
                MbOption(id: "gregorian", label: l10n.t("calendar-gregorian")),
                MbOption(id: "hijri", label: l10n.t("calendar-hijri")),
                MbOption(id: "both", label: l10n.t("calendar-both")),
            ],
            selectedId: draft.calendarDisplay
        ) { draft.calendarDisplay = $0 }
    }

    @ViewBuilder private var languages: some View {
        let options = ["ar", "fr", "en"].map { MbOption(id: $0, label: l10n.t("language-\($0)")) }
        VStack(alignment: .leading, spacing: Tokens.Space.s1) {
            Text(verbatim: l10n.t("setting-enabled-languages")).mbText(theme.type.caption).foregroundStyle(theme.colors.fg)
                .accessibilityAddTraits(.isHeader)
            ForEach(options) { option in
                MbCheckbox(label: option.label, isOn: toggle(option.id, in: \.enabledLanguages))
            }
        }
        MbRadioGroup(
            legend: l10n.t("setting-default-language"), options: options, selectedId: draft.defaultLanguage
        ) { draft.defaultLanguage = $0 }
    }

    /// A checkbox's binding onto one member of a set of the draft.
    private func toggle<Element: Hashable>(_ element: Element, in keyPath: WritableKeyPath<SettingsDraft, Set<Element>>) -> Binding<Bool> {
        Binding(
            get: { draft[keyPath: keyPath].contains(element) },
            set: { on in
                if on { draft[keyPath: keyPath].insert(element) } else { draft[keyPath: keyPath].remove(element) }
            }
        )
    }

    /// The picked image, as the school accepts it: PNG, SVG or WebP as it is, anything else (a camera photo)
    /// as PNG. A picture that cannot be read is dropped, as on Android.
    private func upload(_ item: PhotosPickerItem) async {
        guard let data = try? await item.loadTransferable(type: Data.self) else { return }
        if let type = SettingsChoices.logoContentType(of: data) {
            await model.uploadLogo(data, type: type)
        } else if let png = UIImage(data: data)?.pngData() {
            await model.uploadLogo(png, type: .png)
        }
    }
}

/// Weekdays in the order of the settings list: Monday (1) to Sunday (7).
private let settingsWeekdays = 1...7

/// The lists the selects offer, built once per school and language: they hold hundreds of entries.
struct SettingsChoiceLists: Equatable {
    struct Key: Equatable, Hashable {
        var timezone: String
        var currency: String
        var region: String
        var language: String
        var digits: SchoolDigits

        init(_ school: SettingsData.School?, language: String, digits: SchoolDigits) {
            timezone = school?.timezone ?? ""
            currency = school?.currency ?? ""
            region = school?.phoneRegion ?? ""
            self.language = language
            self.digits = digits
        }
    }

    var zones: [MbOption] = []
    var currencies: [MbOption] = []
    var regions: [MbOption] = []

    init() {}

    init(_ school: SettingsData.School?, language: String, digits: SchoolDigits) {
        let key = Key(school, language: language, digits: digits)
        zones = SettingsChoices.timeZoneOptions(current: key.timezone, language: language, digits: digits)
        currencies = SettingsChoices.currencyOptions(current: key.currency, language: language)
        regions = SettingsChoices.regionOptions(current: key.region, language: language)
    }
}

/// What the last action came to, in the school's language: "saved", the school's refusal, or a translated
/// line when the school did not answer. Never exception text (015 FR-039, FR-041).
struct SettingsOutcome: View {
    let model: SettingsModel
    let ignoring: Set<String>
    var retry: (() -> Void)?

    @Environment(\.l10n) private var l10n

    var body: some View {
        if let failure = model.failure {
            VStack(alignment: .leading, spacing: Tokens.Space.s1) {
                MbBanner(
                    kind: .error, text: failure.userMessage(l10n),
                    actionLabel: retry != nil ? l10n.t("sync-retry") : nil, onAction: retry
                )
                ForEach(model.fieldErrors.filter { !ignoring.contains($0.key) }.sorted { $0.key < $1.key }, id: \.key) { error in
                    MbFieldMessage(text: error.value, isError: true)
                }
            }
        } else if let text = noticeText {
            MbBanner(kind: .success, text: text, onClose: model.clearNotice, closeLabel: l10n.t("action-close"))
        }
    }

    private var noticeText: String? {
        switch model.notice {
        case .saved: l10n.t("settings-saved")
        case .logoSaved: l10n.t("logo-saved")
        case .logoRemoved: l10n.t("logo-removed")
        case .campusAdded: l10n.t("campus-added")
        case .campusArchived: l10n.t("campus-archived")
        case nil: nil
        }
    }
}

/// A titled section on a raised surface.
struct SettingsCard<Content: View>: View {
    let title: String
    @ViewBuilder var content: Content

    @Environment(\.mbTheme) private var theme

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: theme.radius.panel)
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            Text(verbatim: title).mbText(theme.type.heading).foregroundStyle(theme.colors.fg)
                .accessibilityAddTraits(.isHeader)
            content
        }
        .padding(Tokens.Space.s4)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(theme.colors.surface, in: shape)
        .overlay(shape.strokeBorder(theme.colors.line, lineWidth: Tokens.Size.hair))
    }
}

struct SettingsHint: View {
    let text: String
    @Environment(\.mbTheme) private var theme

    init(_ text: String) { self.text = text }

    var body: some View {
        Text(verbatim: text).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
            .fixedSize(horizontal: false, vertical: true)
    }
}
