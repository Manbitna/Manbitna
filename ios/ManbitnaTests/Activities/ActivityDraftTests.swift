import Testing
@testable import Manbitna

/// Issue 172: an edit in the activity form removes that field's message only (047 FR-005).
struct ActivityDraftTests {
    @Test func anEditAnswersItsOwnField() {
        let old = ActivityDraft(name: "زيارة", starts: "09:00")
        #expect(old.edited(since: old).isEmpty)
        var new = old
        new.name = "زيارة المتحف"
        #expect(new.edited(since: old) == ["name"])
        new = old
        new.starts = "08:00"
        #expect(new.edited(since: old) == ["starts", "ends"], "a new start can put the end right")
        new = old
        new.groups = ["g1"]
        new.consent = false
        #expect(new.edited(since: old) == ["students", "reply_by"])
        new = old
        new.summary = "وصف"
        #expect(new.edited(since: old) == ["description"], "the school's name of the field")
    }

    @Test func aChangeUndoneIsNoChange() {
        var draft = ActivityDraft()
        draft.name = "زيارة"
        draft.name = ""
        #expect(draft == ActivityDraft())
    }
}
