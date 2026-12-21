import Testing
@testable import Manbitna

/// 028 FR-032 (M12): حسابي is a menu whose pages share Android's route ids, each with its own bar title.
struct AccountPageTests {
    @Test func pagesKeepAndroidsRouteIdsAndOrder() {
        #expect(AccountPage.allCases.map(\.rawValue) == ["details", "language", "appearance", "notifications", "devices"])
    }

    @Test func everyPageHasATranslatedTitleInEachLanguage() {
        for language in [AppLanguage.ar, .fr, .en] {
            let l10n = L10n(language)
            for page in AccountPage.allCases {
                let title = l10n.t(page.titleKey)
                #expect(!title.isEmpty && title != page.titleKey, "\(page) in \(language)")
            }
            #expect(l10n.t("account-details-note") != "account-details-note")
        }
    }
}
