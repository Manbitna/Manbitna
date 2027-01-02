# 068 · Tuition desk

Round 12 is ready for PR review. The three frames share fictional school data and use 8 January 2027 as today. Reset demo restores the starting balances. No payment, approval, message or export reaches a school.

## Try the desk

From the repository root, run `python3 -m http.server 8765 --bind 127.0.0.1` and open [the tuition desk](http://127.0.0.1:8765/design/mockups/068-tuition/index.html). Use the role menu to switch between director and finance officer. The Android and iPhone frames are browser previews.

[Student picker](student-picker.png) · [Payment](payment.png) · [Sibling payment](sibling-payment.png) · [Reminders](reminders.png) · [Flyers](flyers.pdf) · [Report](report.pdf)

1. In التحصيل, search for منصوري. Open a pupil to see all three children billed to Samir. The account starts with a 1,500 DA advance. Allocate some to a charge or return it with a reason. The printable statement shows what remains.
2. Open Rim’s payment and enter 1,725 DA. Confirm that her brother’s balance stays at 5,000 DA. Open the student picker and choose Adam or Sara. Each starts at zero. Open the receipt to reverse an entry. A reversal keeps the original payment in the journal. A refund returns available credit.
3. Switch to Finance officer. Open Discount or waiver and choose إعفاء for Rim. She has already paid 2,000 DA. The remaining 3,000 DA exceeds the sample approval limit of 1,500 DA. Submit the request and switch to Director to approve or reject it in التسويات. An approved waiver leaves her payment intact. Her brother still has a balance, so their payer remains on the reminder list.
4. In الإعداد, edit the reminder days as director. In التذكيرات, preview the email and notification. Print the pupils without a linked payer account by class. Confirm printing only after the sheets come out. Pay يوسف بن علي and check that he leaves the paper list.
5. In الإعداد, change the monthly fee and due day, preview February by class, then post a batch. Step forward from January to see the posted fees. Add a separate fee or opening balance with its source and optionally split it into two instalments.
6. In المطابقة or التقارير, use the progress page’s period controls. Check today, a month, a term or a custom range. Step back to December and open a receipt. A director can approve an additional charge in January. December’s original figures stay fixed. Print the December report to see the correction separately.

## Periods and lists

The founder asked for existing printable data views and suggested the student progress period selector. The prototype uses the shipped Waha shell, progress styles and data-view classes. Billing month governs the desk and reminders. Transaction dates govern cash and historical reports. The data view holds counted views, search, filters, column choices, sorting, selection and print. On phones the funnel opens the filter sheet. The printer takes selected records or all matching results. The separate flyer action uses the same selection.

The sample covers November and December as closed months, January as open and February as a batch preview. The term examples use only those available transactions. The prototype illustrates a post-close increase. Other correction types, complete receipt documents, delivery failures, multiple payers for one charge and period closure itself still need production rules or separate validation. The mockup uses whole dinars. Account access, scheduling and approvals are simulations.

## Decisions for review

- Try reminders on days 1, 10 and 20. The director can select days 1–28. Recheck the balance before each send, skip fully settled or waived charges and include partial payments.
- Group reminders by verified payer and school. Keep names and amounts behind sign-in. Respect delivery preferences and surface failed delivery separately.
- Print one slip per eligible pupil with name, class, tuition after adjustments, payments and remaining balance. Both staff roles can print in this proposal. Consider anonymous slips with a staff checklist if privacy outweighs distribution speed.
- The prototype adds a review queue for requests above the school limit. Confirm whether staff prefer this to contacting the director in a separate message.

## Handoff

After approval, specify 068 against 006, 007, 017, 037, 041, 046, 050 and 056. Cover date and digit preferences, Arabic review, web and native parity, director MCP parity, tenant isolation, revoked grants and payer links, siblings with different payers, idempotency, demo seed cases, demo mailbox delivery and print audit history. Preserve original ledger entries and use exact minor units.

Chromium checks covered both roles, partial waiver approval, discounts, credit allocation and refund, instalments, fee generation, reversal, paper eligibility, closed figures, custom dates, phone filtering and selection, and A4 printing. The printed December example includes a later correction. Physical printers and native apps were not exercised.

## Round 3 · Print and report review

The founder asked for the student and group print format, more distinctive family slips and a simpler report summary. List printouts now use the shared print stylesheet and school letterhead. Family slips use the school mark, month and class, with cut lines between slips. A single month shows the cash and transfer split under the net amount. A range spanning multiple months adds a comparison table. The progress selector stays above the list. Standard section tabs use the product’s overflow menu.

Chromium rendered 18 rows and a linked correction on one A4 report page. Five reminders took two pages. The phone check opened the overflow menu and navigated to settings. These designs await founder approval.

## Round 4 · Tab actions and tuition on paper

The founder requested removal of the back buttons, header actions for each tab and a new closed-month summary. Each figure now sits under its label. The header opens the report for the selected month. Reminders group digital recipients by payer and paper recipients by class.

The founder also requested the tuition price on each flyer. The printed fee reflects approved adjustments. A partial payment appears alongside the fee and the amount still due. Fold each slip before distribution so other pupils cannot see the amounts.

Checked header actions, a closed month, phone selection, payment and adjustment flows in Chromium. The five-pupil PDF includes one partial payment and uses two A4 sheets.

## Round 5 · One reminder list

Every count in التذكيرات refers to pupils with a balance. Five pupils need paper. Three have a simulated 1 January send through one shared payer account. The next automatic reminder is 10 January. The director can change future days in الإعداد.

Use the header to print pending paper reminders for the current search, class or selection. The data-view printer prints the register itself. After confirming a batch, choose طُبع to reprint it. The sample has no delivery failures. No live messages are sent.

## Round 6 · Payment desk

Open Take payment. Cash and today’s date appear in the summary. Expand it to change the method, date or reference. Round 7 replaces the automatic family split with individual sliders.

Choose تخفيض أو إعفاء. Each charge can stay as billed, receive a fixed discount or have the outstanding balance waived. Enter one reason for the selected changes. Review the revised shares before confirming. Cancelling leaves the account untouched. A full waiver preserves earlier payments and issues no receipt.

For review, the prototype compares the combined reduction with the finance officer’s limit. If it exceeds the limit, the desk sends the selected items for director review and records no payment. The director reviews each item in التسويات. Confirm this approach before specifying the approval policy.

The report and flyers share the app’s Noto Kufi Arabic and IBM Plex Sans Arabic font files. Chromium checks covered a mixed discount and waiver, cancellation, full waiver, director review routing, manual details and PDF rendering.

## Round 7 · One child at a time

The selected charge opens at its full outstanding amount. Drag the slider in 100 DA steps or type a whole-dinar amount. The form shows what will remain. An amount entered above the balance becomes payer credit and stays off other children’s charges.

Adding another charge starts its slider at zero. Each slider changes only its own share. The total follows the chosen amounts. This proposal changes the automatic allocation in 006 FR-007 and needs review before implementation.

Chromium checks covered a phone-width drag, exact entry, adding and removing a sibling, excess credit, a single waiver and a mixed waiver and discount. No native device tests.

## Round 8 · Payment controls

Dragging snaps to 100 DA increments, with a final stop for the exact outstanding balance. Typing preserves whole dinars. Adding a child sits beside the payer. A single child’s discount or waiver sits beside the name. For multiple charges, the adjustment action opens one form for all selected children.

Cash and transfer are visible choices. Choosing transfer opens the date and reference fields. The date expands those fields for cash too. The review button shows the combined amount.

Chromium checks covered a phone-width drag, keyboard steps, an exact 1,725 DA entry, a 1,275 DA balance, date and reference changes, individual and sibling payments, credit, discounts and waivers.

## Round 9 · Choosing siblings

The person-plus button always opens a list, even for one remaining charge. Each row shows the student, class, fee period and balance. Choosing a row’s plus button adds that charge at zero. Closing the list keeps the draft intact.

The payment header keeps the student picker and adjustments together. The percent button opens discounts and waivers. Each extra line makes a minus button available for removing a charge. Tool buttons use icons with Arabic accessible names and hover labels. Payment methods and confirmation buttons use words alone.

## Round 10 · One remaining charge

When only Adam remains, إضافة آدم منصوري adds him at zero in one tap. A separate fee includes its description. With several choices, tap anywhere on the student’s row to add the charge. The payment still goes through review before recording.

## Round 11 · Action icons

Dialog actions use green icons and borders on a pale green background. The close button stays neutral.

## Round 12 · Student search

Open [the student picker](index.html#choose). Search for سمير to find three siblings, then choose الثانية ب to narrow the list to Adam. Select his row to start his payment. The picker keeps its filters separate from the monthly list.

The month appears once above the search field. Each row shows the student’s class, payer when available, and remaining balance. Individual fees include their description.
