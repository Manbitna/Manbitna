#if DEMO
import SwiftUI

/// The demo entrance (feature 017 T027, parity P06; Android `demo/DemoScreens.kt` `DemoEntranceScreen`, 010 US1):
/// what the demo is, the fictional-data notice, the language choice and the role picker. Shown instead of
/// sign-in in the `Demo` build; `onEntered` receives the session of the persona the person picked.
struct DemoEntranceView: View {
    @State private var model: DemoModel
    @State private var chosenLanguage: AppLanguage?
    private let onLanguageChosen: @MainActor (AppLanguage) -> Void
    @Environment(\.l10n) private var l10n

    /// `onLanguageChosen` lets the app root keep the choice as the person's language, so the roles (worded by
    /// the school in the request language) are read again in it; the entrance already switches its own words.
    init(
        api: API,
        onEntered: @escaping @MainActor (DemoEntry) -> Void,
        onLanguageChosen: @escaping @MainActor (AppLanguage) -> Void = { _ in }
    ) {
        self.init(
            model: DemoModel(service: APIDemoService(api: api), onEntered: onEntered),
            onLanguageChosen: onLanguageChosen
        )
    }

    init(model: DemoModel, onLanguageChosen: @escaping @MainActor (AppLanguage) -> Void = { _ in }) {
        _model = State(initialValue: model)
        self.onLanguageChosen = onLanguageChosen
    }

    var body: some View {
        let language = chosenLanguage ?? l10n.language
        DemoEntranceContent(model: model, language: language) { picked in
            chosenLanguage = picked
            onLanguageChosen(picked)
            Task { await model.load(showProgress: false) }
        }
        .appLanguage(language)
        .task { await model.load() }
    }
}

private struct DemoEntranceContent: View {
    let model: DemoModel
    let language: AppLanguage
    let onLanguage: (AppLanguage) -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    var body: some View {
        let colors = theme.colors
        // The title is the first item of the scrolling page, as on Android: a fixed bar would slice the lines
        // scrolling under it right below the title.
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                    Text(verbatim: l10n.t("demo-entrance-title"))
                        .mbText(theme.type.title).foregroundStyle(colors.fg)
                        .accessibilityAddTraits(.isHeader)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding(.bottom, Tokens.Space.s2)
                    languagePicker
                    Text(verbatim: l10n.t("demo-entrance-intro"))
                        .mbText(theme.type.body).foregroundStyle(colors.fg2)
                        .fixedSize(horizontal: false, vertical: true)
                    MbBanner(kind: .warning, text: l10n.t("demo-entrance-warning"))
                    banner
                    Text(verbatim: l10n.t("demo-entrance-roles"))
                        .mbText(theme.type.heading).foregroundStyle(colors.fg)
                        .accessibilityAddTraits(.isHeader)
                        .padding(.top, Tokens.Space.s2)
                }
                .padding(.horizontal, Tokens.Space.s4)
                .padding(.vertical, Tokens.Space.s4)
                roles
            }
        }
        // Below the status bar, as Android's `statusBarsPadding`: the page does not scroll under the clock.
        .clipped()
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(colors.bg)
    }

    private var languagePicker: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s1) {
            Text(verbatim: l10n.t("demo-entrance-language"))
                .mbText(theme.type.caption).foregroundStyle(theme.colors.fg)
                .accessibilityAddTraits(.isHeader)
            MbSegmented(
                options: AppLanguage.allCases.map { MbOption(id: $0.rawValue, label: l10n.t("language-\($0.rawValue)")) },
                selectedId: language.rawValue,
                enabled: !model.isBusy
            ) { id in
                if let picked = AppLanguage(rawValue: id), picked != language { onLanguage(picked) }
            }
        }
    }

    @ViewBuilder private var banner: some View {
        if let notice = model.notice {
            MbBanner(
                kind: notice.isError ? .error : .info,
                text: text(of: notice.message),
                actionLabel: model.phase == .failed ? l10n.t("sync-retry") : nil,
                onAction: model.phase == .failed ? { Task { await model.load() } } : nil
            )
        } else if model.hasCopy {
            MbBanner(kind: .info, text: l10n.t("demo-entrance-continue"))
        }
    }

    @ViewBuilder private var roles: some View {
        switch model.phase {
        case .loading:
            MbSkeleton(rows: 4).padding(.horizontal, Tokens.Space.s4)
        case .failed:
            EmptyView()
        case .ready:
            LazyVStack(spacing: 0) {
                ForEach(model.personas) { persona in
                    MbListRow(
                        primary: "\(persona.role) — \(persona.name)",
                        secondary: persona.summary,
                        selected: persona.key == model.activePersona && model.hasCopy,
                        enabled: !model.isBusy,
                        onTap: { Task { await model.enter(persona.key) } },
                        trailing: {
                            if model.entering == persona.key { MbSpinner() }
                        }
                    )
                }
            }
        }
    }

    private func text(of message: DemoMessage) -> String {
        switch message {
        case .fluent(let id): l10n.t(id)
        case .sentence(let sentence): sentence
        }
    }
}
#endif
