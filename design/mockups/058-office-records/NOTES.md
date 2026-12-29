# Office records on desktop

The founder approved round four in Plannotator on 29 December 2026. See the [desktop office records specification](../../../specs/058-office-records/spec.md). Open [the prototype](index.html) through the local server. The English strip switches screens and opens a design note. It belongs to the review only. All people and numbers are fictional.

| Entry point | What got in the way | Proposed change |
| --- | --- | --- |
| [Student overview](overview.png) from the roster | Six header actions compete with the student’s name. Withdrawal and graduation sit beside everyday tasks. The school number has no label. | Put identity, labelled number and enrolment date together. Keep the presence request visible. Move status changes into the menu and give each follow-up link one home. |
| [Family links](family.png) from the student tabs | A number floats beside the name. Permission flags run together, far from call and invite. | Label the contact order. Group each guardian’s actions with their phone and show three aligned permissions. Compare the first contact with the mother. |
| [Guardian directory](directory.png) from Family links | The generic status column could refer to the phone, identity or account. Missing numbers look like missing verification. | Name the phone check explicitly. Reserve amber for numbers awaiting confirmation. Ask for the missing email after the director chooses دعوة. |
| [Guardian profile](guardian.png) from the first directory row | The invitation spans the page while the number, history and edit controls are scattered. | Place phone and history together. Keep the invitation full width inside the account section. Separate identity verification from the relationship to each child. |
| [Group roster](group.png) from the student overview | Duplicate add buttons and repeated teacher details squeeze the roster. Truncation hides the only distinguishing digits of an unnamed guardian. | Use one add action, a short group summary and separate columns for guardian and relationship. Group management opens from the menu. |
| [Progress](progress.png) from the student overview | Two banners repeat the name and results. Large empty panels push the comparison below the fold. | Keep one identity band. Show absence, memorisation and repetition for the selected period, followed by goals and teacher notes. |

## Founder feedback, round 1

The founder submitted ten annotations. This revision groups them by task.

- Student and relationship actions use the [table dropdown](overview-actions.png) anchored to the trigger. Individual invite buttons read دعوة. The invitation collects a missing email.
- The photo control sits on the student avatar. Try [inline editing](overview-edit.png) on either profile. Save updates fictional values in memory. Cancel restores the original values. Reload resets the demo.
- Search follows the view counts in RTL order. Try the relationship filter on the roster or account filter in the directory. Additional controls can wrap as space runs out.
- Remove comparisons. Only the summary and shared progress layout are in scope. The three other tabs show their positions only. 058 FR-013 limits the exception to the desktop summary.

## Narrow desktop and inline editing, round 3

The fixed 1180 px minimum cut off the left edge of the page. At 1058 px the navigation rail now takes 206 px and both profile columns remain visible. Below 1011 px the rail shows icons. Phone layouts remain outside this review.

Try [editing a student](overview-narrow.png) or [editing a guardian](guardian-narrow.png). The four student values become controls in their existing cells. Guardian identity remains visible and requires office verification. Save and Cancel replace Edit. When a correction requires a reason, Save asks for it before applying the change.

Chromium measured each card, label and value before Edit, during Edit and after Cancel at 860, 960, 1024, 1058, 1068, 1120, 1180, 1280 and 1400 px. The rectangles matched exactly at each width.

## Guardian permissions and contact order, round 4

The profiles now use the same fields and select controls as the app. Use the pencil beside [the three permissions](family-rights.png) on either record. After a change, Save asks for the effective date and reason required by 002 FR-007. The demo treats 29 December 2026 as today. Future dates show a preview only.

Choose تعديل الترتيب to [move a guardian up or down](order.png). Save changes the first contact on the overview. Cancel keeps the previous order. 058 FR-009 adds the audit reason required by 002 FR-007. The current relationship form edits the relationship and three flags.

## Approved direction

- Keep the presence request as the student header action for continuity with the current workflow.
- Use the existing unnamed guardian reference consistently in the directory, roster and detail views.


## Scope and checks

Waha provides the palette, lattice, fonts, icons, tabs and controls. The prototype simulates the director rail and data views. Try filtering unconfirmed phones, searching for 083, opening that guardian and following the child link. The roster links to the same student. Other records are examples. Menus show placement only. No data changes, calls or invitations occur.

Chromium checks covered 1280 and 1400 px widths, 56 px directory and roster rows, search, filtering, sorting, selection, column choice, record links, phone history and period navigation. Print uses the browser preview. Phone layouts and production implementation remain outside this round.

Keep existing contact visibility and invitation permissions, including for the overview contact. Reuse the production data view and test restricted access and long names. No new school data, delivery channels, push events or MCP operations proposed.
