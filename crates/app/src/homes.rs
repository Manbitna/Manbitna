//! What each role's home shows (feature 001 T045; web-routes.md "Role homes", openapi `Home`).
//!
//! The sections of a role, in order, with the Fluent messages of their titles and of their empty
//! states. In 001 every section is empty: features 002 to 007 fill them. Both surfaces read this
//! table, so the web and the Android app always agree on which sections a role has.

use domain::{Permission, Role};

/// One section of a home.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SectionDef {
    /// The `id` of openapi `HomeSection`.
    pub id: &'static str,
    /// Fluent message of the heading.
    pub title_key: &'static str,
    /// Fluent message of the empty state (`EmptyState.key`).
    pub empty_key: &'static str,
}

const fn section(id: &'static str, title_key: &'static str, empty_key: &'static str) -> SectionDef {
    SectionDef { id, title_key, empty_key }
}

const TODAYS_GROUPS: SectionDef = section("todays_groups", "section-todays-groups", "empty-todays-groups");
const UNCOVERED: SectionDef = section("uncovered_sessions", "section-uncovered-sessions", "empty-uncovered-sessions");
const MISSING_REGISTERS: SectionDef = section("missing_registers", "section-missing-registers", "empty-missing-registers");
const NOTICES: SectionDef = section("notices", "section-notices", "empty-notices");
const BALANCES: SectionDef = section("balances", "section-authorised-balances", "empty-authorised-balances");
const ENROLMENT: SectionDef = section("enrolment_queue", "section-enrolment-queue", "empty-enrolment-queue");
const TIMETABLE: SectionDef = section("timetable", "section-timetable", "empty-timetable");
const COVER_DESK: SectionDef = section("cover_desk", "section-cover-desk", "empty-cover-desk");
const REGISTERS_DUE: SectionDef = section("registers_due", "section-registers-due", "empty-registers-due");
const OFFICE_INBOX: SectionDef = section("office_inbox", "section-office-inbox", "empty-office-inbox");
const NEXT_SESSION: SectionDef = section("next_session", "section-next-session", "empty-next-session");
const TODAYS_CLASSES: SectionDef = section("todays_classes", "section-todays-classes", "empty-todays-classes");
const MY_ATTENDANCE: SectionDef = section("my_attendance", "section-my-attendance", "empty-my-attendance");
const CHILDREN: SectionDef = section("children", "section-child-chooser", "empty-child-chooser");
const DUE_INSTALMENTS: SectionDef = section("due_instalments", "section-due-instalments", "empty-due-instalments");
const RECEIPTS: SectionDef = section("receipts", "section-receipts", "empty-receipts");
const OPEN_PAY_RECORDS: SectionDef = section("open_pay_records", "section-open-pay-records", "empty-open-pay-records");

/// The sections of `role`'s home for a membership holding `permissions`, in order.
///
/// - The director's authorised balances need `tuition` or `salary_visibility`.
/// - The teacher's cover desk exists only for the designated cover coordinator (feature 004), so it
///   is not listed here.
/// - The finance officer's due instalments and receipts need `tuition`; the open pay records need
///   `salary_visibility`. Each is hidden without its grant (web-routes.md).
pub fn sections(role: Role, permissions: &[Permission]) -> Vec<SectionDef> {
    let has = |p: Permission| permissions.contains(&p);
    match role {
        Role::Director => {
            let mut list = vec![TODAYS_GROUPS, UNCOVERED, MISSING_REGISTERS, NOTICES];
            if has(Permission::Tuition) || has(Permission::SalaryVisibility) {
                list.push(BALANCES);
            }
            list
        }
        Role::Administrator => vec![ENROLMENT, TIMETABLE, COVER_DESK, REGISTERS_DUE, OFFICE_INBOX],
        Role::Teacher => vec![REGISTERS_DUE, NEXT_SESSION, NOTICES],
        Role::Student => vec![TODAYS_CLASSES, NOTICES, MY_ATTENDANCE],
        Role::Guardian => vec![CHILDREN],
        Role::FinanceOfficer => {
            let mut list = Vec::new();
            if has(Permission::Tuition) {
                list.push(DUE_INSTALMENTS);
                list.push(RECEIPTS);
            }
            if has(Permission::SalaryVisibility) {
                list.push(OPEN_PAY_RECORDS);
            }
            list
        }
    }
}

/// A sensitive area a home links to (feature 001 T077, FR-017): the tuition area and the teacher pay
/// area. 006 and 007 fill them; until then each shows its empty state. Each exists for a membership
/// only with its own grant, and the page enforces the same rule (`domain::Action::ViewTuition`,
/// `ViewSalary`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AreaDef {
    pub id: &'static str,
    pub title_key: &'static str,
    pub empty_key: &'static str,
    /// The path after `/s/{slug}/{role}/`.
    pub path: &'static str,
}

pub const TUITION_AREA: AreaDef =
    AreaDef { id: "tuition", title_key: "area-tuition-title", empty_key: "area-tuition-empty", path: "finance/tuition" };
pub const PAY_AREA: AreaDef =
    AreaDef { id: "pay", title_key: "area-pay-title", empty_key: "area-pay-empty", path: "finance/pay" };

/// The sensitive areas of `role`'s home for a membership holding `permissions`: tuition needs
/// `tuition`, teacher pay needs `salary_visibility`, and only a role that can ever reach finance has
/// either. Salary visibility is never a default, so a director sees no pay area until it is granted.
pub fn areas(role: Role, permissions: &[Permission]) -> Vec<AreaDef> {
    let mut list = Vec::new();
    if role.is_finance_capable() {
        if permissions.contains(&Permission::Tuition) {
            list.push(TUITION_AREA);
        }
        if permissions.contains(&Permission::SalaryVisibility) {
            list.push(PAY_AREA);
        }
    }
    list
}

#[cfg(test)]
mod tests {
    use super::*;
    use arabic::DigitSystem;
    use i18n::{Lang, Translator};

    fn ids(role: Role, grants: &[Permission]) -> Vec<&'static str> {
        sections(role, grants).iter().map(|s| s.id).collect()
    }

    #[test]
    fn each_role_has_its_sections_in_order() {
        assert_eq!(
            ids(Role::Director, &[]),
            ["todays_groups", "uncovered_sessions", "missing_registers", "notices"]
        );
        assert_eq!(
            ids(Role::Director, &[Permission::Tuition]),
            ["todays_groups", "uncovered_sessions", "missing_registers", "notices", "balances"]
        );
        assert_eq!(
            ids(Role::Administrator, &[]),
            ["enrolment_queue", "timetable", "cover_desk", "registers_due", "office_inbox"]
        );
        assert_eq!(
            ids(Role::Teacher, &[Permission::CoverAnnouncements]),
            ["registers_due", "next_session", "notices"]
        );
        assert_eq!(ids(Role::Student, &[]), ["todays_classes", "notices", "my_attendance"]);
        assert_eq!(ids(Role::Guardian, &[]), ["children"]);
    }

    #[test]
    fn the_finance_officer_sees_only_what_a_grant_allows() {
        assert!(ids(Role::FinanceOfficer, &[]).is_empty());
        assert_eq!(ids(Role::FinanceOfficer, &[Permission::Tuition]), ["due_instalments", "receipts"]);
        assert_eq!(ids(Role::FinanceOfficer, &[Permission::SalaryVisibility]), ["open_pay_records"]);
        assert_eq!(
            ids(Role::FinanceOfficer, &[Permission::Tuition, Permission::SalaryVisibility]),
            ["due_instalments", "receipts", "open_pay_records"]
        );
    }

    #[test]
    fn the_areas_follow_the_grants_and_never_open_with_another() {
        let ids = |role, grants: &[Permission]| areas(role, grants).iter().map(|a| a.id).collect::<Vec<_>>();
        assert!(ids(Role::Director, &[Permission::ManageRoles, Permission::ContactVisibility]).is_empty());
        assert_eq!(ids(Role::Director, &[Permission::Tuition]), ["tuition"]);
        assert_eq!(ids(Role::Administrator, &[Permission::Tuition]), ["tuition"]);
        assert_eq!(ids(Role::FinanceOfficer, &[Permission::SalaryVisibility]), ["pay"]);
        assert_eq!(ids(Role::FinanceOfficer, &[Permission::Tuition, Permission::SalaryVisibility]), ["tuition", "pay"]);
        for role in [Role::Teacher, Role::Student, Role::Guardian] {
            assert!(ids(role, &Permission::ALL).is_empty(), "{role:?}");
        }
    }

    #[test]
    fn every_section_has_arabic_words() {
        let tr = Translator::new(Lang::Ar, DigitSystem::Latn);
        for role in Role::ALL {
            for s in sections(role, &Permission::ALL) {
                for key in [s.title_key, s.empty_key] {
                    assert_ne!(tr.t(key), key, "{} of {}", key, role.as_str());
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The office home in the Waha layout (012 T026, T027; FR-021, FR-025 to FR-027)
// ---------------------------------------------------------------------------------------------

use chrono::{DateTime, Datelike, NaiveDate, Timelike, Utc};
use db::homes::OfficeHome;
use i18n::{Args, Translator};

use crate::render::SchoolFormat;
use crate::ui::Stat;

/// One part of a proportional bar, drawn as an SVG rectangle (CSP-safe: no inline style).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Segment {
    pub kind: &'static str,
    pub x: i64,
    pub w: i64,
}

/// The parts of `parts` laid end to end, empty parts left out.
pub fn segments(parts: &[(&'static str, i64)]) -> Vec<Segment> {
    let mut x = 0;
    parts
        .iter()
        .filter(|(_, w)| *w > 0)
        .map(|&(kind, w)| {
            let s = Segment { kind, x, w };
            x += w;
            s
        })
        .collect()
}

/// A decision of the director (FR-021): a count on a tile, what it is, one detail line, one action.
#[derive(Clone, Debug, Default)]
pub struct Decision {
    pub id: &'static str,
    pub count: String,
    /// `late` (overdue: needs attention first) or `school` (waits for a decision). A row with
    /// nothing to do is not built (FR-045).
    pub tone: &'static str,
    pub title: String,
    pub detail: String,
    pub flag: String,
    pub action_label: String,
    pub action_href: String,
    /// Filled for the first overdue row only; every other row is outlined (FR-045).
    pub primary: bool,
    /// Where to post a second action done without leaving the home (FR-048); empty for none.
    pub remind_href: String,
    pub remind_label: String,
}

/// Something to know rather than decide (FR-045): notice reach, contracts ending. One quiet line
/// under the decisions; it never keeps the calm state away.
#[derive(Clone, Debug, Default)]
pub struct InfoLine {
    pub id: &'static str,
    pub text: String,
    pub action_label: String,
    pub action_href: String,
}

/// Today's attendance block.
#[derive(Clone, Debug, Default)]
pub struct MarksBlock {
    pub present: String,
    pub of_expected: String,
    pub total: i64,
    pub bar: Vec<Segment>,
    pub chips: Vec<Stat>,
    pub foot: String,
    pub details_href: String,
    pub absent_label: String,
    pub absent_href: String,
    /// Before any register is sent: the message, with the expected total in place of a large zero.
    pub empty: String,
    pub expected: String,
    pub expected_label: String,
    /// What "expected" counts, in one line (FR-051).
    pub hint: String,
}

#[derive(Clone, Debug, Default)]
pub struct TimelineRow {
    pub time: String,
    pub title: String,
    pub detail: String,
    /// The dated session's own page, with this home as its return (027 FR-007).
    pub href: String,
}

/// One of the home's quick tasks (027 FR-014 view 1): a plain link to an existing flow.
#[derive(Clone, Debug, Default)]
pub struct QuickTask {
    pub label: String,
    pub hint: String,
    pub icon: &'static str,
    pub href: String,
}

/// One session of today in the home's table: time, the group (a link to its session page), the teacher and
/// where its register stands (012 FR-021).
#[derive(Clone, Debug, Default)]
pub struct DayRow {
    pub time: String,
    pub group: String,
    pub href: String,
    pub teacher: String,
    pub status_kind: &'static str,
    pub status: String,
}

/// The "today's sessions" panel of the office home (027 view 1).
#[derive(Clone, Debug, Default)]
pub struct DayPanel {
    pub rows: Vec<DayRow>,
    pub more_label: String,
    pub href: String,
    pub hint: String,
    pub empty: String,
}

#[derive(Clone, Debug, Default)]
pub struct Timeline {
    pub done: String,
    pub done_detail: String,
    pub now: String,
    pub rows: Vec<TimelineRow>,
    pub empty: String,
    pub more: String,
    pub href: String,
}

#[derive(Clone, Debug, Default)]
pub struct Tile {
    pub label: String,
    pub teacher: String,
    pub ratio: String,
    pub enrolled: i64,
    pub capacity: i64,
    pub full: bool,
    /// A group without a capacity has no bar (F22): it would look full.
    pub has_capacity: bool,
    pub href: String,
}

#[derive(Clone, Debug, Default)]
pub struct Tiles {
    pub count: String,
    pub tiles: Vec<Tile>,
    pub foot: String,
    pub more: String,
    pub href: String,
}

#[derive(Clone, Debug, Default)]
pub struct NoticeCard {
    pub quote: String,
    pub meta: String,
    pub href: String,
}

/// A labelled action of the header band.
#[derive(Clone, Debug, Default)]
pub struct BandAction {
    pub label: String,
    pub icon: &'static str,
    pub href: String,
    /// `sand` (the accent, the main action) or `ghost` (outlined on the school colour).
    pub variant: &'static str,
}

/// The phone home's «classes now» block (033 FR-026): the running classes, else the next ones.
#[derive(Clone, Debug, Default)]
pub struct RunningBlock {
    pub title: String,
    pub more_label: String,
    pub href: String,
    pub rows: Vec<TimelineRow>,
    pub empty: String,
}

/// Submitted registers out of the ones expected today.
#[derive(Clone, Debug)]
pub struct RegisterMeter {
    pub done: usize,
    pub expected: usize,
    pub count: String,
}

/// The phone home's day summary (033 FR-026), as the apps': registers done, absentees, groups, pupils.
/// An empty href hides its link.
#[derive(Clone, Debug, Default)]
pub struct SummaryBlock {
    pub absent_href: String,
    pub groups_href: String,
    pub students_href: String,
    /// Filled by the handler from today's register states.
    pub registers: Option<RegisterMeter>,
    pub registers_href: String,
}

pub fn register_meter(states: &[db::registers::DayRegisterState], fmt: &SchoolFormat, tr: Translator) -> RegisterMeter {
    let done = states.iter().filter(|s| s.state == domain::attendance::RegisterState::Submitted).count();
    let args = Args::new().str("done", fmt.digits(&done.to_string())).str("expected", fmt.digits(&states.len().to_string()));
    RegisterMeter { done, expected: states.len(), count: tr.t_args("home-registers-done-count", &args) }
}

/// The classes under way at `clock` (`HH:MM`), else the ones starting next (as the apps' home).
/// shortcut: reads the home's first five unfinished sessions; a school with more classes at once
/// sees five and "all of today's". Raise `db::homes::BLOCK_ROWS` if that happens.
fn running_block(home: &OfficeHome, root: &str, clock: &str, fmt: &SchoolFormat, tr: Translator) -> RunningBlock {
    let mut rows: Vec<_> = home.upcoming.iter().filter(|s| s.start.as_str() <= clock && clock < s.end.as_str()).collect();
    let running = !rows.is_empty();
    if !running {
        let next = home.upcoming.iter().map(|s| &s.start).filter(|start| start.as_str() > clock).min();
        rows = home.upcoming.iter().filter(|s| Some(&s.start) == next).collect();
    }
    let interval = |s: &db::homes::DaySession| fmt.range_of(&s.start, &s.end);
    let shared = rows.first().filter(|f| rows.iter().all(|s| (&s.start, &s.end) == (&f.start, &f.end))).map(|f| interval(f));
    let heading = tr.t(if running { "home-running-tag" } else if rows.is_empty() { "today-sessions-title" } else { "section-next-session" });
    RunningBlock {
        title: shared.as_ref().map_or_else(|| heading.clone(), |i| format!("{heading} · {i}")),
        more_label: tr.t("home-open-today"),
        href: format!("{root}/office/today"),
        empty: if rows.is_empty() { tr.t("home-timeline-empty") } else { String::new() },
        rows: rows
            .iter()
            .map(|s| TimelineRow {
                time: String::new(),
                title: s.group.clone(),
                detail: [shared.is_none().then(|| interval(s)), s.teacher.clone(), s.room.clone()].into_iter().flatten().collect::<Vec<_>>().join(" · "),
                href: crate::page::with_return(&format!("{root}/sessions/{}/register", s.id), &format!("{root}/")),
            })
            .collect(),
    }
}

/// What the office home page shows, in FR-021 order.
#[derive(Clone, Debug, Default)]
pub struct OfficeHomeView {
    /// The page itself, fetched again every few minutes while it is visible (FR-047).
    pub refresh_href: String,
    pub date: String,
    pub greeting: String,
    pub sub: String,
    pub now: String,
    pub actions: Vec<BandAction>,
    /// Whether the viewer may see any decision at all; the block shows even when none is left.
    pub decisions_shown: bool,
    pub decisions_title: String,
    /// Only rows with something to do, overdue first (FR-045).
    pub decisions: Vec<Decision>,
    /// The calm "nothing needs you now" state when no row is left (edge case, FR-045).
    pub calm: String,
    pub info: Vec<InfoLine>,
    pub marks_title: String,
    pub marks: Option<MarksBlock>,
    pub timeline_title: String,
    pub timeline: Option<Timeline>,
    pub groups_title: String,
    pub groups: Option<Tiles>,
    pub notice_title: String,
    pub notice: Option<NoticeCard>,
    /// "مهام سريعة": register a pupil, open a group, the week's timetable (027 view 1); each only where the
    /// viewer may open its page.
    pub quick_title: String,
    pub quick: Vec<QuickTask>,
    /// The «يحتاج انتباهك» block, first on the page; `None` hides it (027 FR-028).
    pub attention: Option<AttentionBlock>,
    pub day_title: String,
    pub day: Option<DayPanel>,
    /// Phone widths only (033 FR-026).
    pub running: Option<RunningBlock>,
    pub summary: Option<SummaryBlock>,
}

/// What the viewer may see on the office home (FR-027): the caller decides from the policy.
#[derive(Clone, Copy, Debug, Default)]
pub struct OfficeAccess {
    pub registers: bool,
    pub enrolment: bool,
    pub cover: bool,
    pub groups: bool,
    pub staff: bool,
    pub inbox: bool,
    pub timetable: bool,
}

impl OfficeAccess {
    /// What this person may see on the office home. A finance officer is not office staff, so every
    /// flag is false for them (they read only the fee block).
    pub fn of(actor: &db::context::Actor) -> Self {
        use domain::Action;
        let office = actor.role.is_office();
        let may = crate::page::may;
        OfficeAccess {
            registers: office,
            enrolment: office && may(actor, Action::ListStudents),
            cover: office && may(actor, Action::CoverDesk),
            groups: office && may(actor, Action::ViewGroups),
            staff: office && may(actor, Action::ViewStaffDirectory),
            inbox: office && may(actor, Action::ViewInbox),
            timetable: office && may(actor, Action::ViewDraftTimetable),
        }
    }

    /// Whether the decision block shows at all (it shows its calm state when no row is left).
    pub fn decisions_shown(&self) -> bool {
        self.registers || self.enrolment || self.cover
    }
}

/// One row of the decision block before it has words: the part the web page and the JSON summary
/// share, so both list the same rows in the same order (012 FR-044, FR-045, FR-052).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecisionRow {
    /// `uncovered`, `registers`, `absent` or `enrolment`.
    pub id: &'static str,
    pub count: i64,
    /// Overdue (`late`) rows come first; the others wait for a decision.
    pub late: bool,
    /// The one filled action: the first overdue row only.
    pub primary: bool,
}

/// The rows that need the director's action: an uncovered session today first, then overdue
/// registers, then what waits: pupils to contact, enrolment requests (FR-045). A row with a zero count is not built.
pub fn decision_rows(home: &OfficeHome, access: OfficeAccess) -> Vec<DecisionRow> {
    let mut rows = Vec::new();
    let mut push = |id, count, late| rows.push(DecisionRow { id, count, late, primary: false });
    if access.cover && home.uncovered > 0 {
        push("uncovered", home.uncovered, true);
    }
    if access.registers && home.outstanding > 0 {
        push("registers", home.outstanding, true);
    }
    if access.registers && home.absent_to_contact > 0 {
        push("absent", home.absent_to_contact, false);
    }
    if access.enrolment && home.applicants > 0 {
        push("enrolment", home.applicants, false);
    }
    if let Some(first) = rows.first_mut().filter(|r| r.late) {
        first.primary = true;
    }
    rows
}

// ---------------------------------------------------------------------------------------------
// Foundation 038–040 (2026-12-20): 027 FR-028 to FR-033, the shared «يحتاج انتباهك» card list
// ---------------------------------------------------------------------------------------------

/// How many cards the block shows before «عرض الكل (n)» (027 FR-030).
pub const ATTENTION_SHOWN: usize = 5;

/// How a card's action opens (openapi `AttentionAction.presentation`). On the web a `Sheet` opens as
/// a centred modal on desktop and a bottom sheet on narrow screens, a `Page` is a plain link; never a
/// side drawer (FR-029).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presentation {
    Sheet,
    Page,
}

impl Presentation {
    pub fn as_str(self) -> &'static str {
        match self {
            Presentation::Sheet => "sheet",
            Presentation::Page => "page",
        }
    }
}

/// A card's one primary action (openapi `AttentionAction`); there is no secondary action (FR-029).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AttentionAction {
    pub label: String,
    /// The key the phone apps resolve through their registry.
    pub route: String,
    /// The item the route opens.
    pub id: Option<String>,
    pub presentation: Presentation,
    /// Where the web goes (a page, or the page that opens the sheet); not part of the JSON.
    pub href: String,
}

/// One card of the needs-attention list (openapi `AttentionCard`), with every word already in the
/// viewer's language. A feature (038, 039, 040) builds its cards through an [`AttentionProvider`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AttentionCard {
    /// Stable per item, e.g. `presence_request:<uuid>`.
    pub id: String,
    /// The card type code; the icon follows it ([`AttentionCard::icon`]).
    pub kind: String,
    /// The translated kind word shown beside the icon, never the icon alone (FR-029).
    pub word: String,
    pub title: String,
    /// One line.
    pub status: String,
    pub action: AttentionAction,
    pub urgent: bool,
    pub escalated: bool,
    /// When the item started needing attention.
    pub since: DateTime<Utc>,
}

impl AttentionCard {
    /// The sprite icon of the kind; a kind no icon is known for gets the generic bell, as the apps do.
    /// 038 to 040 add their kinds here with their feature.
    pub fn icon(&self) -> &'static str {
        match self.kind.as_str() {
            // 040 behaviour notes
            crate::behaviour::CARD_INCIDENT => "triangle-alert",
            crate::behaviour::CARD_FOLLOW_UP => "calendar",
            _ => "bell",
        }
    }
}

/// Puts cards in FR-030 order: escalated urgent first, then the other urgent, then the rest; newest
/// `since` first inside each group (the id breaks a tie, so the order never flickers).
pub fn order_attention(cards: &mut [AttentionCard]) {
    let rank = |c: &AttentionCard| match (c.urgent, c.escalated) {
        (true, true) => 0,
        (true, false) => 1,
        _ => 2,
    };
    cards.sort_by(|a, b| rank(a).cmp(&rank(b)).then(b.since.cmp(&a.since)).then_with(|| a.id.cmp(&b.id)));
}

/// What a feature implements to put its cards on the office home (FR-033). Called for each viewer at
/// every read, inside the request's own transaction, so the school context and what the viewer may
/// open are checked now: a provider returns only the cards the viewer could open in its feature
/// (FR-031), and a card whose item is handled is simply not returned again (FR-032).
pub trait AttentionProvider: Send + Sync {
    fn cards<'a, 'b>(
        &'a self,
        req: &'a db::context::Request<'b>,
        tr: Translator,
    ) -> crate::http::BoxFuture<'a, db::Result<Vec<AttentionCard>>>;
}

/// The providers a build registers. Production registers none yet, so the block is empty there until
/// 038 to 040 land; handlers take it as an optional `Extension`, and tests add a test-only provider.
#[derive(Clone)]
pub struct AttentionProviders(Vec<std::sync::Arc<dyn AttentionProvider>>);

/// The production providers: what a handler uses when no `Extension` overrides them.
impl Default for AttentionProviders {
    fn default() -> Self {
        Self(vec![
            // 039 exceptional session
            std::sync::Arc::new(crate::extra_sessions::attention::Cards),
            // 040 behaviour notes
            std::sync::Arc::new(crate::behaviour::AttentionCards),
        ])
    }
}

impl AttentionProviders {
    pub fn new(providers: Vec<std::sync::Arc<dyn AttentionProvider>>) -> Self {
        Self(providers)
    }

    /// The viewer's cards, ordered. Only a director or administrator has the block (027 FR-028), so
    /// for any other role no provider is even asked: a provider's own role check is the second guard.
    pub async fn collect(&self, req: &db::context::Request<'_>, tr: Translator) -> db::Result<Vec<AttentionCard>> {
        let mut cards = Vec::new();
        if req.actor.role.is_office() {
            // 038: the presence cards are built in; a build adds its other providers.
            let builtin: [&dyn AttentionProvider; 1] = [&crate::presence::cards::PresenceCards];
            for p in self.0.iter().map(|p| p.as_ref()).chain(builtin) {
                cards.extend(p.cards(req, tr).await?);
            }
            order_attention(&mut cards);
        }
        Ok(cards)
    }
}

/// The block of the web page: the first five cards, the rest behind «عرض الكل (n)».
#[derive(Clone, Debug, Default)]
pub struct AttentionBlock {
    pub title: String,
    pub show_all: String,
    pub shown: Vec<AttentionCard>,
    pub more: Vec<AttentionCard>,
}

/// The block for `cards` (already ordered); `None` when there is no card, so the page hides it.
pub fn attention_block(mut cards: Vec<AttentionCard>, tr: Translator) -> Option<AttentionBlock> {
    if cards.is_empty() {
        return None;
    }
    let total = cards.len();
    let more = cards.split_off(ATTENTION_SHOWN.min(total));
    Some(AttentionBlock {
        title: tr.t("attention-title"),
        show_all: tr.t_args("attention-show-all", &Args::new().num("count", total as i64)),
        shown: cards,
        more,
    })
}

/// The quiet information lines under the decisions (FR-045), by id: `notice` while some families have
/// not opened the latest live notice, `contracts` while one ends inside the window.
pub fn info_ids(home: &OfficeHome, access: OfficeAccess) -> Vec<&'static str> {
    let mut ids = Vec::new();
    if home.reach.as_ref().is_some_and(|r| access.inbox && !r.archived && r.families > r.opened) {
        ids.push("notice");
    }
    if access.staff && !home.contracts.is_empty() {
        ids.push("contracts");
    }
    ids
}

/// The short word of a mark (حاضر، غائب، متأخر، بعذر).
pub fn mark_word(tr: Translator, kind: &str) -> String {
    if kind == "excused" { tr.t("mark-excused-short") } else { tr.t(&format!("mark-{kind}")) }
}

/// `names` joined, then how many of `total` are not shown (FR-049).
fn names_and_more(names: &[String], total: i64, sep: &str, key: &str, tr: Translator) -> String {
    let mut line = names.join(sep);
    let rest = total - names.len() as i64;
    if rest > 0 && !names.is_empty() {
        line.push_str(sep);
        line.push_str(&tr.t_args(key, &Args::new().num("count", rest)));
    }
    line
}

/// Labels of the groups whose sessions are over: at most this many by name (F20).
const DONE_GROUPS_SHOWN: usize = 3;

/// The quotation of a notice on the home, in characters; a longer body ends with an ellipsis (FR-049).
const QUOTE_CHARS: usize = 160;

/// The quotation of a notice on the home: cut at [`QUOTE_CHARS`] with an ellipsis (FR-049).
pub fn quote(body: &str) -> String {
    let mut q: String = body.chars().take(QUOTE_CHARS).collect();
    if body.chars().nth(QUOTE_CHARS).is_some() {
        q = q.trim_end().to_string();
        q.push('…');
    }
    q
}

/// The hour «صباح الخير» becomes «مساء الخير» on every home (012 FR-021), and the key of the greeting at `now`.
const EVENING_FROM: u32 = 12;

pub fn greeting_key(fmt: &SchoolFormat, now: DateTime<Utc>) -> &'static str {
    if fmt.local(now).hour() < EVENING_FROM { "home-greeting-morning" } else { "home-greeting-evening" }
}

/// Builds the office home from its one-statement read and the state of today's `registers`. `root` is `/s/{slug}/{role}`.
#[allow(clippy::too_many_arguments)]
pub fn office_view(
    home: &OfficeHome,
    registers: &crate::schedule::RegisterIndex,
    access: OfficeAccess,
    person: &str,
    root: &str,
    today: NaiveDate,
    now: DateTime<Utc>,
    fmt: &SchoolFormat,
    tr: Translator,
) -> OfficeHomeView {
    let n = |v: i64| fmt.digits(&v.to_string());
    let clock = fmt.local(now).format("%H:%M").to_string();
    let weekday = tr.t(&format!("weekday-{}", today.weekday().number_from_monday()));
    let mut actions = Vec::new();
    if access.inbox {
        actions.push(BandAction { label: tr.t("home-action-new-notice"), icon: "pencil", href: format!("{root}/inbox/compose"), variant: "secondary" });
    }

    // Only rows with something to do (FR-045), in `decision_rows` order. Notice reach and contracts
    // are information lines.
    let mut decisions = Vec::new();
    for row in decision_rows(home, access) {
        let mut d = match row.id {
            "uncovered" => Decision {
                id: "uncovered",
                tone: "late",
                title: tr.t("home-decision-uncovered"),
                detail: home.first_uncovered.as_ref().map_or_else(
                    || tr.t("home-decision-uncovered-some"),
                    |s| {
                        let time = fmt.range_of(&s.start, &s.end);
                        tr.t_args("home-decision-uncovered-first", &Args::new().str("group", s.group.clone()).str("time", time))
                    },
                ),
                action_label: tr.t("home-decision-uncovered-action"),
                action_href: format!("{root}/cover"),
                ..Decision::default()
            },
            "registers" => {
                let detail = home.oldest_outstanding.as_ref().map(|o| {
                    tr.t_args(
                        "home-decision-registers-oldest",
                        &Args::new().str("group", o.group.clone()).str("date", fmt.session_day(o.date)).str("time", fmt.range_of(&o.start, &o.end)),
                    )
                });
                let remind = home.oldest_outstanding.as_ref().map(|o| format!("{root}/sessions/{}/register/remind", o.session_id));
                Decision {
                    id: "registers",
                    remind_href: remind.unwrap_or_default(),
                    remind_label: tr.t("home-remind"),
                    tone: "late",
                    title: tr.t("home-decision-registers"),
                    detail: detail.unwrap_or_default(),
                    action_label: tr.t("home-decision-registers-action"),
                    action_href: {
                        let (from, to) = crate::schedule::overdue_window(today);
                        format!("{root}/registers/outstanding?from={from}&to={to}")
                    },
                    ..Decision::default()
                }
            }
            "absent" => Decision {
                id: "absent",
                tone: "school",
                title: tr.t("home-decision-absent"),
                action_label: tr.t("home-decision-absent-action"),
                action_href: format!("{root}/attendance/absent"),
                ..Decision::default()
            },
            _ => Decision {
                id: "enrolment",
                tone: "school",
                title: tr.t("home-decision-enrolment"),
                detail: names_and_more(&home.applicant_names, home.applicants, " · ", "home-and-more-people", tr),
                flag: if home.applicants_unverified > 0 {
                    tr.t_args("home-decision-enrolment-unverified", &Args::new().num("count", home.applicants_unverified))
                } else {
                    String::new()
                },
                action_label: tr.t("home-decision-enrolment-action"),
                action_href: format!("{root}/students?view=applicant"),
                ..Decision::default()
            },
        };
        d.count = n(row.count);
        d.primary = row.primary;
        decisions.push(d);
    }
    let decisions_shown = access.decisions_shown();
    let calm = if decisions_shown && decisions.is_empty() { tr.t("home-decisions-calm") } else { String::new() };

    let mut info = Vec::new();
    if let Some(r) = home.reach.as_ref().filter(|r| access.inbox && !r.archived && r.families > r.opened) {
        info.push(InfoLine {
            id: "notice",
            text: format!(
                "{}: {} · {}",
                tr.t("home-decision-notice"),
                n(r.families - r.opened),
                tr.t_args("home-notice-read", &Args::new().num("opened", r.opened).num("families", r.families))
            ),
            action_label: tr.t("home-decision-notice-action"),
            action_href: format!("{root}/inbox/notices/{}/recipients", r.notice_id),
        });
    }
    if let Some(c) = home.contracts.first().filter(|_| access.staff) {
        let first = tr.t_args("home-info-contract", &Args::new().str("name", c.name.clone()).str("date", fmt.date(c.ends_on)));
        info.push(InfoLine {
            id: "contracts",
            text: format!(
                "{}: {}",
                tr.t("home-decision-contracts"),
                names_and_more(&[first], home.contracts_total, " · ", "home-and-more-people", tr)
            ),
            action_label: tr.t("home-decision-contracts-action"),
            action_href: format!("{root}/office/staff"),
        });
    }

    let m = &home.marks;
    let marks = access.registers.then(|| MarksBlock {
        present: n(m.present),
        of_expected: tr.t_args("home-marks-of", &Args::new().num("expected", m.expected.max(m.marked()))),
        total: m.expected.max(m.marked()).max(1),
        bar: segments(&[("present", m.present), ("late", m.late), ("absent", m.absent), ("excused", m.excused)]),
        chips: [("present", m.present), ("late", m.late), ("absent", m.absent), ("excused", m.excused)]
            .into_iter()
            .map(|(k, v)| Stat { kind: k.into(), label: mark_word(tr, k), value: n(v) })
            .collect(),
        foot: tr.t_args("home-marks-unexcused", &Args::new().num("count", m.absent)),
        details_href: format!("{root}/office/today"),
        absent_label: tr.t("home-marks-absent-list"),
        absent_href: format!("{root}/attendance/absent"),
        empty: if m.marked() == 0 { tr.t("home-marks-empty") } else { String::new() },
        expected: if m.expected > 0 { n(m.expected) } else { String::new() },
        expected_label: tr.t("home-marks-expected"),
        hint: if m.expected > 0 { tr.t("home-marks-hint") } else { String::new() },
    });

    let timeline = access.groups.then(|| Timeline {
        done: if home.done > 0 { tr.t_args("home-timeline-done", &Args::new().num("count", home.done)) } else { String::new() },
        done_detail: {
            let shown: Vec<String> = home.done_groups.iter().take(DONE_GROUPS_SHOWN).cloned().collect();
            names_and_more(&shown, home.done_groups.len() as i64, "، ", "home-and-more-groups", tr)
        },
        now: tr.t_args("home-now", &Args::new().str("time", fmt.time(now))),
        rows: home
            .upcoming
            .iter()
            .map(|s| TimelineRow {
                time: fmt.range_of(&s.start, &s.end),
                href: crate::page::with_return(&format!("{root}/sessions/{}/register", s.id), &format!("{root}/")),
                title: s.group.clone(),
                detail: [s.room.clone(), s.teacher.clone()].into_iter().flatten().collect::<Vec<_>>().join(" · "),
            })
            .collect(),
        empty: if home.upcoming.is_empty() { tr.t("home-timeline-empty") } else { String::new() },
        // One pattern for "see all" links (FR-051): "all …", with the count when rows are left out.
        more: if home.upcoming_total > home.upcoming.len() as i64 {
            format!("{} ({})", tr.t("home-open-today"), n(home.upcoming_total))
        } else {
            tr.t("home-open-today")
        },
        href: format!("{root}/office/today"),
    });

    let groups = (access.groups && home.groups_total > 0).then(|| Tiles {
        // The count and "view all (N)" only say something when tiles are left out (F8).
        count: if home.groups_total > home.groups.len() as i64 {
            tr.t_args("home-groups-count", &Args::new().num("count", home.groups_total))
        } else {
            String::new()
        },
        tiles: home
            .groups
            .iter()
            .map(|g| {
                let cap = g.capacity.unwrap_or(0);
                Tile {
                    label: g.label.clone(),
                    teacher: g.teacher.clone().unwrap_or_default(),
                    ratio: if cap > 0 { fmt.digits(&format!("{}/{}", g.enrolled, cap)) } else { n(g.enrolled) },
                    enrolled: g.enrolled.min(cap.max(g.enrolled)),
                    capacity: cap.max(g.enrolled).max(1),
                    full: cap > 0 && g.enrolled >= cap,
                    has_capacity: cap > 0,
                    href: format!("{root}/office/groups/{}", g.id),
                }
            })
            .collect(),
        foot: tr.t_args(
            "home-groups-seats",
            &Args::new().str("seats", fmt.digits(&format!("{}/{}", home.seats_taken, home.seats_total))).num("full", home.groups_full),
        ),
        more: tr.t("home-open-groups"),
        href: format!("{root}/office/groups"),
    });

    let notice = home.reach.as_ref().filter(|r| !r.archived).and_then(|r| {
        Some(NoticeCard {
            quote: quote(r.body.as_deref()?),
            meta: fmt.datetime(r.published_at),
            href: format!("{root}/inbox/notices/{}", r.notice_id),
        })
    });

    let day = access.groups.then(|| DayPanel {
        rows: home
            .day
            .iter()
            .map(|s| {
                let (status_kind, status) = if s.cancelled {
                    ("neutral", tr.t("schedule-chip-cancelled"))
                } else {
                    crate::schedule::register_cell(registers.find(s.id, s.group_id, today), s.start <= clock, tr)
                };
                DayRow {
                    time: fmt.range_of(&s.start, &s.end),
                    group: s.group.clone(),
                    href: crate::page::with_return(&format!("{root}/sessions/{}/register", s.id), &format!("{root}/")),
                    teacher: s.teacher.clone().unwrap_or_default(),
                    status_kind,
                    status,
                }
            })
            .collect(),
        more_label: tr.t("home-open-details"),
        href: format!("{root}/office/today"),
        hint: tr.t("home-day-hint"),
        empty: if home.day.is_empty() { tr.t("home-timeline-empty") } else { String::new() },
    });

    let running = access.groups.then(|| running_block(home, root, &clock, fmt, tr));
    let link = |allowed: bool, path: &str| if allowed { format!("{root}/{path}") } else { String::new() };
    let summary = (access.registers || access.groups).then(|| SummaryBlock {
        absent_href: link(access.registers, "attendance/absent"),
        groups_href: link(access.groups, "office/groups"),
        students_href: link(access.enrolment, "students"),
        registers: None,
        registers_href: link(access.registers, "office/today"),
    });

    OfficeHomeView {
        running,
        summary,
        refresh_href: format!("{root}/"),
        date: format!("{weekday} {}", fmt.date(today)),
        greeting: tr.t_args(greeting_key(fmt, now), &Args::new().str("name", person.to_string())),
        sub: format!("{weekday} {}\u{3000}\u{2022}\u{3000}{}", fmt.date(today), fmt.time(now)),
        now: tr.t_args("home-now", &Args::new().str("time", fmt.time(now))),
        actions,
        decisions_shown,
        decisions_title: tr.t("home-decisions-title"),
        decisions,
        calm,
        info,
        marks_title: tr.t("home-marks-title"),
        marks,
        timeline_title: tr.t("home-timeline-title"),
        timeline,
        groups_title: tr.t("groups-title"),
        groups,
        notice_title: tr.t("home-notice-title"),
        notice,
        attention: None,
        day_title: tr.t("home-timeline-title"),
        day,
        quick_title: tr.t("home-quick-title"),
        quick: {
            let mut quick = Vec::new();
            if access.enrolment {
                quick.push(QuickTask { label: tr.t("home-action-enrol"), hint: tr.t("home-quick-enrol-hint"), icon: "user-plus", href: format!("{root}/students/new") });
            }
            if access.groups {
                quick.push(QuickTask { label: tr.t("home-quick-group"), hint: tr.t("home-quick-group-hint"), icon: "users", href: format!("{root}/office/groups") });
            }
            if access.timetable {
                quick.push(QuickTask { label: tr.t("home-quick-week"), hint: tr.t("home-quick-week-hint"), icon: "calendar-days", href: format!("{root}/office/timetables") });
            }
            quick
        },
    }
}

#[cfg(test)]
mod office_tests {
    use super::*;
    use arabic::DigitSystem;
    use i18n::Lang;

    #[test]
    fn a_capped_name_list_says_how_many_more() {
        let tr = Translator::new(Lang::Ar, DigitSystem::Latn);
        let names = ["بلال".to_string(), "رياض".to_string()];
        assert_eq!(names_and_more(&names, 2, " · ", "home-and-more-people", tr), "بلال · رياض");
        let line = names_and_more(&names, 5, " · ", "home-and-more-people", tr);
        assert!(line.starts_with("بلال · رياض · ") && line.contains('3'), "{line}");
        assert_eq!(names_and_more(&[], 4, " · ", "home-and-more-people", tr), "", "no names, no tail");
    }

    fn school() -> db::context::SchoolContext {
        db::context::SchoolContext {
            slug: "x".into(),
            status: "active".into(),
            name_ar: "مدرسة".into(),
            name_latin: None,
            timezone: "Africa/Algiers".into(),
            today: NaiveDate::from_ymd_opt(2026, 12, 10).unwrap(),
            currency: "DZD".into(),
            currency_minor_units: 2,
            weekend_days: vec![5, 6],
            digit_system: "latn".into(),
            month_names: "maghreb".into(),
            calendar_display: "gregorian".into(),
            default_language: "ar".into(),
            enabled_languages: vec!["ar".into()],
            attendance_mode: "daily".into(),
            phone_region: "DZ".into(),
            palette_id: "sidr".into(),
            typeface: "readex_pro".into(),
            logo_object_key: None,
            contact_phone: None,
            contact_email: None,
            contact_address: None,
        }
    }

    /// Group 1 has one late register for its whole day (daily mode); nobody else has a register.
    fn index(home: &OfficeHome) -> crate::schedule::RegisterIndex {
        let states: Vec<_> = home
            .day
            .first()
            .map(|s| db::registers::DayRegisterState {
                session_id: s.id,
                group_id: s.group_id,
                date: NaiveDate::from_ymd_opt(2026, 12, 10).unwrap(),
                scope: domain::attendance::Scope::Day,
                state: domain::attendance::RegisterState::Untouched,
                overdue: true,
            })
            .into_iter()
            .collect();
        crate::schedule::RegisterIndex::new(&states)
    }

    fn session(n: u128, group: u128, start: &str, end: &str, label: &str) -> db::homes::DaySession {
        db::homes::DaySession {
            id: uuid::Uuid::from_u128(n),
            group_id: uuid::Uuid::from_u128(group),
            cancelled: false,
            start: start.into(),
            end: end.into(),
            group: label.into(),
            room: None,
            teacher: Some("أمينة".into()),
        }
    }

    #[test]
    fn todays_table_says_where_each_register_stands() {
        // 012 FR-021: a daily register covers every lesson of the group; a cancelled lesson says so.
        let day = vec![
            session(1, 1, "08:00", "09:00", "أ"),
            session(2, 1, "11:00", "12:00", "أ"),
            db::homes::DaySession { cancelled: true, ..session(3, 2, "16:00", "17:00", "ب") },
            session(4, 3, "17:00", "18:00", "ج"),
        ];
        let v = view(&OfficeHome { day, ..OfficeHome::default() });
        let status: Vec<_> = v.day.unwrap().rows.into_iter().map(|r| (r.status_kind, r.status)).collect();
        let tr = Translator::new(Lang::Ar, DigitSystem::Latn);
        let late = ("absent", tr.t("outstanding-overdue"));
        assert_eq!(status, [late.clone(), late, ("neutral", tr.t("schedule-chip-cancelled")), ("", String::new())]);
    }

    #[test]
    fn the_greeting_turns_at_noon_in_the_schools_time() {
        // 012 FR-021. The fictional school is one hour ahead of UTC.
        let tr = Translator::new(Lang::Ar, DigitSystem::Latn);
        let fmt = crate::render::SchoolFormat::new(&school(), tr);
        let at = |h, m| NaiveDate::from_ymd_opt(2026, 12, 10).unwrap().and_hms_opt(h, m, 0).unwrap().and_utc();
        assert_eq!(greeting_key(&fmt, at(10, 59)), "home-greeting-morning");
        assert_eq!(greeting_key(&fmt, at(11, 0)), "home-greeting-evening");
    }

    fn view(home: &OfficeHome) -> OfficeHomeView {
        let tr = Translator::new(Lang::Ar, DigitSystem::Latn);
        let school = school();
        let access = OfficeAccess { registers: true, enrolment: true, cover: true, groups: true, staff: true, inbox: true, timetable: true };
        let today = school.today;
        let now = today.and_hms_opt(9, 0, 0).unwrap().and_utc();
        office_view(home, &index(home), access, "نبيلة", "/s/x/director", today, now, &crate::render::SchoolFormat::new(&school, tr), tr)
    }

    #[test]
    fn only_rows_with_something_to_do_show_and_the_calm_state_can_appear() {
        // FR-045: nothing to do leaves no row and shows the calm line.
        let calm = view(&OfficeHome::default());
        assert!(calm.decisions_shown && calm.decisions.is_empty() && !calm.calm.is_empty());
        // Overdue first; the filled action only on the overdue row.
        let busy = view(&OfficeHome { outstanding: 2, applicants: 3, absent_to_contact: 4, ..OfficeHome::default() });
        let ids: Vec<_> = busy.decisions.iter().map(|d| (d.id, d.primary)).collect();
        assert_eq!(ids, [("registers", true), ("absent", false), ("enrolment", false)]);
        assert!(busy.calm.is_empty());
        // Only applicants waiting: no row is overdue, so no action is filled.
        let waiting = view(&OfficeHome { applicants: 1, ..OfficeHome::default() });
        assert!(waiting.decisions.iter().all(|d| !d.primary));
        // The card names applicants, so it opens their view (002 FR-029).
        assert!(waiting.decisions[0].action_href.ends_with("/students?view=applicant"));
    }

    #[test]
    fn the_phone_home_follows_the_apps_order() {
        // FR-026. `view` reads at 10:00 school time.
        let later = session(2, 2, "11:00", "12:00", "ب");
        let v = view(&OfficeHome { outstanding: 2, upcoming: vec![session(1, 1, "09:30", "10:30", "أ"), later.clone()], ..OfficeHome::default() });
        let titles = |v: &OfficeHomeView| v.running.as_ref().unwrap().rows.iter().map(|r| r.title.clone()).collect::<Vec<_>>();
        assert_eq!(titles(&v), ["أ"], "the running class, not the later one");
        let next = view(&OfficeHome { upcoming: vec![later], ..OfficeHome::default() });
        assert_eq!(titles(&next), ["ب"], "else the next one");
        assert!(v.summary.is_some());

        let page = include_str!("../templates/homes/director.html");
        let at = ["home::attention(", "home::decisions(", "home::classes_now(", "home::day_summary(", "home::quick_tasks("]
            .map(|m| page.find(m).unwrap_or_else(|| panic!("{m} is missing")));
        assert!(at.is_sorted(), "{at:?}");
        // What differs from desktop is CSS only, under 600px.
        let css = include_str!("../../../static/css/components/home.css");
        let phone = &css[css.find("/* 033 FR-026").expect("the phone order rules")..];
        for rule in [
            ".of-phone {\n  display: none;",
            "@media (max-width: 599px)",
            ".of-grid > [data-block=\"timeline\"] {\n    display: none;",
            ".of-page > [data-block=\"attention\"] {\n    order: -2;",
            ".of-page > .center-home-entry {\n    order: -1;",
        ] {
            assert!(phone.contains(rule), "{rule}");
        }
    }
}

#[cfg(test)]
mod attention_tests {
    use super::*;
    use arabic::DigitSystem;
    use chrono::{Duration, TimeZone};
    use i18n::Lang;

    fn card(id: &str, urgent: bool, escalated: bool, minutes_ago: i64) -> AttentionCard {
        AttentionCard {
            id: id.into(),
            kind: "k".into(),
            word: "w".into(),
            title: "t".into(),
            status: "s".into(),
            action: AttentionAction { label: "l".into(), route: "r".into(), id: None, presentation: Presentation::Page, href: "/".into() },
            urgent,
            escalated,
            since: Utc.with_ymd_and_hms(2026, 12, 20, 10, 0, 0).unwrap() - Duration::minutes(minutes_ago),
        }
    }

    fn ids(cards: &[AttentionCard]) -> Vec<&str> {
        cards.iter().map(|c| c.id.as_str()).collect()
    }

    #[test]
    fn escalated_urgent_first_then_urgent_then_newest_first() {
        // FR-030. An escalated card that is not urgent is not ranked as urgent.
        let mut cards = vec![
            card("old", false, false, 90),
            card("urgent", true, false, 50),
            card("new", false, false, 5),
            card("esc", true, true, 200),
            card("esc-not-urgent", false, true, 1),
            card("urgent-newer", true, false, 10),
        ];
        order_attention(&mut cards);
        assert_eq!(ids(&cards), ["esc", "urgent-newer", "urgent", "esc-not-urgent", "new", "old"]);
    }

    #[test]
    fn equal_times_keep_a_stable_order() {
        let mut cards = vec![card("b", false, false, 5), card("a", false, false, 5)];
        order_attention(&mut cards);
        assert_eq!(ids(&cards), ["a", "b"]);
    }

    #[test]
    fn the_block_shows_five_and_keeps_the_rest_behind_show_all() {
        let tr = Translator::new(Lang::Ar, DigitSystem::Latn);
        assert!(attention_block(Vec::new(), tr).is_none(), "hidden when empty");
        let cards = |n: usize| (0..n).map(|i| card(&i.to_string(), false, false, i as i64)).collect::<Vec<_>>();
        let five = attention_block(cards(5), tr).unwrap();
        assert_eq!((five.shown.len(), five.more.len()), (5, 0));
        let seven = attention_block(cards(7), tr).unwrap();
        assert_eq!((seven.shown.len(), seven.more.len()), (5, 2));
        assert_eq!(ids(&seven.shown), ["0", "1", "2", "3", "4"]);
        assert!(seven.show_all.contains('7') && seven.show_all.contains("عرض الكل"), "{}", seven.show_all);
        assert_eq!(seven.title, tr.t("attention-title"));
    }

    #[test]
    fn the_catalog_has_the_block_words_in_every_language() {
        for lang in [Lang::Ar, Lang::Fr, Lang::En] {
            let tr = Translator::new(lang, DigitSystem::Latn);
            for key in ["attention-title", "attention-kind-generic"] {
                assert_ne!(tr.t(key), key, "{key} in {lang:?}");
            }
            assert!(tr.t_args("attention-show-all", &Args::new().num("count", 7)).contains('7'), "attention-show-all in {lang:?}");
        }
    }
}
