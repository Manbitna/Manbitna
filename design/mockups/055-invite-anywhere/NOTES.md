# 055 · Invite from anywhere: mockup notes

Status: **approved, founder, round 6 (2026-12-27)**.

`index.html` is built by `build.py` from pages captured from the demo school (`cargo run -p devserver
--features demo`, director), with only the invite controls added. Account states are invented. Phone
frames are the real web pages at phone width; no native Android or iPhone frames are drawn.

Open `index.html` over HTTP from the repo root. `overview.png` is the whole page. Fictional school.

## Screens drawn

1. Teachers, students, guardians and people lists: «الحساب» column, row button, ⋯ menu, selection bar.
2. Teacher, guardian and student pages.
3. Sent with undo, missing email, role choice, bulk summary.
4. Absent pupils and the director's home.
5. Phone width.

## Founder feedback, round 1 (2026-12-27), and what changed

- Invited state looked unfinished: now a status chip, with resend and cancel in ⋯.
- Role chips: replaced (see round 4).
- Use existing buttons and the data view: header action, data-view row action, bulk bar, sheet, toast.
- Mockup must match the rendered product: built from captured pages.

Not redrawn from round 1: group page, search, new-message picker, notice recipient preview.

## Founder feedback, round 2 (2026-12-27), decided

- The selection bar gets an icon button, like print and unselect. No labelled button.
- A new button takes the style of its neighbours: icon only beside icon buttons, labelled beside
  labelled ones, never taking the filled first place in a header band.

## Founder feedback, round 3 (2026-12-27), decided

- Teacher record: invite is a big button at the bottom of the info card, only without an account.
  The guardian record follows the same rule.
- No full-width button in a header band. A lone header action is an icon button.

## Founder feedback, round 4 (2026-12-27)

- Role picker: decided, reuse the shipped «دعوة شخص» sheet as it is, person preselected. It ships as
  a full-height side panel (`.action-sheet`), against the no-side-drawer rule; drawn centred. The
  spec has to say whether to change it.
- Guardian row has too many actions: three options drawn (A swap with «مراسلة», B status in the
  detail line, C call and invite with ⋯). Open; recommended C.

## Founder feedback, round 5 (2026-12-27), decided

- Redesign the invite form once, for every place it is used: one autocomplete for the person; role
  preset; permissions follow the role (`domain::Permission::applies_to`), closed by default.
- This replaces "reuse the shipped sheet" from round 4.
- Teachers can only receive phone numbers, cover announcements and card scanning: the policy denies
  the rest. Changing that would be a policy change.

Where the same form or picker lives: People invite sheet (web, Android `PeopleScreen`, iPhone
`PeopleViews`), add-employee invitation (003 FR-022), the grants page's permission list (web, Android
`GrantsScreen`).

## Approval, round 6 (2026-12-27)

Founder approved the mockup. The guardian row layout (A, B, C) was not picked; the spec assumes C
(call and invite, the rest under ⋯), the recommendation, until the founder says otherwise.

## What the data view needs

An account column (the last optional column gives up its place), one row action, two menu items, one
bulk action. On phones the invited state joins the row's second line.

## Entry points

Every place a director or administrator sees a person: the People, students, guardians and staff
lists and pages, group pages, search, the new-message picker, the absence follow-up, the notice
recipient preview and the home.

## What the product already gives

Invitations with expiry, revoke, resend and a daily email quota (001, 016, 050). Inviting while
enrolling a pupil (002 FR-022) and while adding an employee (003 FR-022). An «invite» item in the
People list's row menu and a form that asks for person, role, grants, photo and dates.

Missing: a button anywhere else, one-tap sending, invitation state on people rows, bulk invite.
The guardian page only links to People.

## Limits the design keeps

- An account needs an email (001 FR-008), so a person without one always costs one field.
- Invitations stay per person and single-use (001 FR-006, FR-007). No shared or open link.
- Only holders of `ManageInvitations` see the control.

## Open questions, with recommendations

1. Send on the first tap, or confirm first? **Recommended:** send at once when the email is on file
   and the role is obvious; the toast revokes. The email itself cannot be recalled.
2. Role and grants: **Recommended:** take the role from context (guardian, teacher, student), ask
   only for non-teaching staff, give no extra grants and no dates. «خيارات أكثر» opens the full form.
3. Student row with several guardians: **Recommended:** open a short list with one button each and
   «دعوة الجميع».
4. Pupils' own accounts: **Recommended:** only from the pupil's page, never in bulk.
5. A WhatsApp or copy-link option? **Recommended:** not now. Sign-in still needs the email code, and
   a link passed around is easy to send to the wrong person.
6. Bulk over the daily email quota: **Recommended:** queue the rest for the next day and say so.
7. Teachers asking the office to invite a family: **Recommended:** out of scope.

## To put in the spec

Demo seed data with people in each state; the demo mailbox already stores invitations; Android and
iPhone parity; MCP and JSON API parity (bulk invite, invitation state on people); audit of every
invitation (001 FR-020); access tests (other school, teacher, finance); native screens for any page
that does not have them yet.
