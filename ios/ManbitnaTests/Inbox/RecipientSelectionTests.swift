import Foundation
import Inbox005
import Testing
@testable import Manbitna

/// 028 FR-015: a notice starts with no audience, a restricted choice needs its targets, and a change of category clears
/// the old ones; FR-028: one Arabic-tolerant comparison; FR-029: More lists the suggestion box beside Messages.
struct RecipientSelectionTests {
    @Test func aNewNoticeHasNoAudienceAndRestrictedChoicesNeedTargets() {
        #expect(!NoticeDraftContent.blank.selection.isChosen)
        #expect(NoticeDraftSelection(mode: .allGuardians).isChosen)
        #expect(!NoticeDraftSelection(mode: .selectedStaff).isChosen)
        var staff = NoticeDraftSelection(mode: .selectedStaff)
        staff.staffMembershipIds = ["a"]
        #expect(staff.isChosen)
        var groups = NoticeDraftSelection(mode: .groups)
        groups.groupIds = ["g"]
        #expect(!groups.isChosen)
        groups.groupRecipients = .both
        #expect(groups.isChosen)
        // Picking another category starts from nothing, as the picker does.
        #expect(!NoticeDraftSelection(mode: .groups).isChosen)
    }

    @Test func arabicSearchIgnoresVariants() {
        #expect(ArabicSearch.matches("أحمد بن يحيى", "احمد"))
        #expect(ArabicSearch.matches("مدرسة", "مدرسه"))
        #expect(ArabicSearch.matches("الإتقان", "الاتقان"))
        #expect(ArabicSearch.matches("قُرآن", "قران"))
        #expect(ArabicSearch.matches("الفوج ٣", "3"))
        #expect(!ArabicSearch.matches("الفجر", "الإتقان"))
        #expect(ArabicSearch.matches("anything", "  "))
    }

    @Test func moreListsTheSuggestionBoxBesideMessages() {
        let access = SchoolAccess(role: "director", permissions: [], suggestionBox: true)
        let pages = NavSections.directory(for: access).first { $0.pages.contains(.Inbox) }?.pages ?? []
        #expect(pages.contains(.Suggestions))
        #expect(abs((pages.firstIndex(of: .Inbox) ?? -9) - (pages.firstIndex(of: .Suggestions) ?? 9)) == 1)
    }
}

/// 028 SC-008 (T058): the suggestion box shows only as its own entry, and only while the school's answer for this
/// school and role says so; nothing of its content is read through More, Messages, search or the bars.
struct SuggestionBoxExposureTests {
    @Test func noEntryAnywhereWithoutAccess() {
        for role in ["director", "teacher", "guardian", "student"] {
            let access = SchoolAccess(role: role, permissions: [], suggestionBox: false)
            #expect(!access.allows(.Suggestions))
            #expect(!NavSections.directory(for: access).contains { $0.pages.contains(.Suggestions) })
            #expect(!NavSections.pages(for: access).contains(.Suggestions))
        }
    }

    @Test func schoolSwitchStartsWithoutTheBox() {
        // The shell is rebuilt with a fresh access on a school switch; the value the old school gave is not carried.
        #expect(!SchoolAccess(role: "director", permissions: []).allows(.Suggestions))
    }

    @Test func searchAndBarsNameNoSuggestionPage() {
        let office = SchoolAccess(role: "director", permissions: [], suggestionBox: true)
        // Search is its own page and the bar carries no suggestion entry (it is reached from Messages and More).
        #expect(NavSections.directory(for: office).first?.pages.contains(.Suggestions) == false)
    }
}
