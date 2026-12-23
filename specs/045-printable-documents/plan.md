# Plan: 045 printable documents

**Spec**: [spec.md](spec.md) · **Mockups**: `design/mockups/045-printable-documents/`

## Approach

1. `app::pdf`: a `PdfRenderer` port in `Services` (`render(html) -> bytes, browser_ms`, or busy /
   unavailable). Worker adapter: `env.BROWSER.quickAction("pdf", …)` (no token), JavaScript off and
   every network request refused: fonts and images are inline. Devserver: a local Chrome. Tests: a fake that returns
   the HTML behind a `%PDF` marker.
2. Templates in `crates/app/templates/print/`: standalone HTML with inline CSS; page footer from CSS
   `@page` margin boxes; school logo and photos inline as data URIs.
3. One response helper: audit in the request's transaction, render, record usage, commit. On busy,
   roll back to the savepoint taken before any print record, then count the refusal.
4. The existing routes keep their paths and checks and answer `application/pdf`. The HTML print
   templates and their scripts are deleted.
5. Usage: two `usage_daily` metrics, `browser_ms` (limit 600,000 a day) and `pdf_refused` (alert from
   7 a day), added through `app.record_pdf_usage`, the only new function the app may call.
6. Infra: `"browser": {"binding": "BROWSER"}` in the rendered wrangler config;
   `compatibility_date` at least 2026-03-24.
7. Apps: download the bytes; Android hands them to `PrintManager`, iPhone to Quick Look.
8. The progress certificate is a document too (A4 landscape).

## Constitution check

- Principle VIII, new vendor feature: Browser Run, behind the port; replacement path is any headless
  Chrome (the devserver already uses one). Constitution 1.12.0 records server PDFs and paying for
  Browser Run when needed.
- Principles II, III: no new read path; each document is built by the handler that built the page.
- 10 ms CPU: the Worker only builds HTML and streams the answer; rendering time is not Worker CPU.
  Cards stay in batches of 30 to fit 50 subrequests.

## Complexity tracking

| Addition | Why | Simpler option rejected because |
|---|---|---|
| Browser Run binding | identical, well shaped Arabic PDFs on every device | browser printing differs per device; a Rust PDF writer redraws every layout by hand |

## Privacy

The document (names, and on cards photos and birth dates) goes to Browser Run, run by Cloudflare,
which already hosts the application. Cloudflare says it does not retain HTML or PDFs for this call
([FAQ](https://developers.cloudflare.com/browser-run/faq/)). The Law 18-07 gate is unchanged: no real
data until it is settled. Name Browser Run in the privacy policy (035) before rollout.

## Paying

Free: 10 browser minutes a day, one request every 10 seconds. Paid: 10 hours a month included, then
$0.09 an hour. Upgrade when `/ops/usage` alerts on either metric.
