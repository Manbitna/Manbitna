# Web routes: Demo School (010)

These routes exist only in builds with the `demo` feature (research R1). A build without it
answers 404 to every one of them (`crates/app/tests/demo_absent.rs`). The pages use the 009
components and follow 001's conventions: Fluent strings, the CSP nonce, htmx without inline
scripts.

| Method & path | Purpose | Spec |
|---|---|---|
| `GET /` | **Entrance**. It shows:<ul><li>the demo's name and a two-sentence description;</li><li>the warning not to type real personal data (banner #33, warning);</li><li>the personas as list rows (#22): role, fictional name, one line on what that role does and sees;</li><li>the language switch (ar, fr, en);</li><li>"things to try" for each persona (US6).</li></ul>When the visitor already has a live copy, it says "continue where you left off" and the persona list opens that copy. When the copy has ended, it shows a short notice (FR-017). | FR-004, US1, US6 |
| `POST /demo/enter` | Form field `persona`. It creates the copy on a first visit (`demo_new_copy`), sets the `mb_demo` and session cookies, and redirects 303 to the persona's home. Answers:<ul><li>**busy** or **address limit reached:** the entrance with a banner (#33);</li><li>**copy ended:** the entrance with a notice.</li></ul> | FR-005, FR-007, FR-009 |
| `POST /demo/role` | Form field `persona`. Switches to another persona of the same copy (`demo_enter`) and redirects 303 to that persona's home. | US1-2 |
| `GET /demo/mailbox` | The copy's demo mailbox: one list row per message (#22), newest first, with recipient, kind, time and subject. A message opens in a sheet (#36) through htmx, or as a page without JavaScript. The empty state (#37) says that messages the school would send appear here. | FR-012, US4 |
| `GET /demo/mailbox/{id}` | One message, as a page or a sheet fragment. | US4 |
| `POST /demo/start-over` | After the confirmation dialog (#35), erases the visitor's copy, makes a fresh one with the same persona, and redirects 303 to its home. | FR-009 |
| `GET /sign-in`, `GET /i/{token}` | In demo builds, `/sign-in` redirects 303 to `/`. The invitation page shows the invitation with a notice that accepting is not available in the demo. | R5 |

## The demo bar (in `layouts/app.html`, demo builds only)

The bar is a full-width band above the school header, with the school's palette left untouched. It
shows:
- the words «مدرسة تجريبية» and the short warning about real data;
- "change role", a select of the personas (#8) that posts to `/demo/role`;
- "demo mailbox", a link;
- "start over", which opens the confirmation dialog (#35).

On phones the bar keeps the words and puts the three actions in a menu. It is printed on no page
(print CSS).

## Headers

Every response of a demo build carries `X-Robots-Tag: noindex, nofollow`, and the base layout adds
`<meta name="robots" content="noindex">` (FR-015).
