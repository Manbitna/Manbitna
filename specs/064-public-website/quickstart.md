# Quickstart & Validation Guide: Public website (`064-public-website`)

## Prerequisites

- Rust toolchain (`cargo`), Node.js (`npx` for `esbuild` in `build-static.sh`, optional for JS budget check), and OpenTofu (`tofu`, optional for `infra/` format/validate check).
- No database is required to render or test the public website routes (`/`, `/fr`, `/en`), though setting `DATABASE_URL_OWNER` and `MANBITNA_REQUIRE_DB=1` also exercises school-subdomain integration tests in `crates/app/tests/us1.rs`.

## 1. Export and check translations

```sh
cargo run -p i18n-export
cargo test -p i18n
```

Expected: `ar.ftl`, `fr.ftl` and `en.ftl` parse cleanly with symmetric `vitrine-*` keys and zero missing messages.

## 2. Run targeted Rust route, SEO, CSP and host-scoping tests

```sh
cargo test -p app --test vitrine --test http
```

Expected:
- `GET /`, `GET /fr` and `GET /en` on `manbitna.com` return `200 OK` with `ar`/`rtl`, `fr`/`ltr` and `en`/`ltr`, valid CSP nonces on inline JSON-LD, zero inline `style=` attributes, zero mockup review controls, all 8 palettes, all tab panels, `.preview-layout` filter overlays, `https://demo.manbitna.com` and `mailto:contact@manbitna.com` links, and `/privacy` links.
- `GET /fr/` and `GET /en/` return `308 Permanent Redirect` to `/fr` and `/en`.
- `GET /` on `sidr.manbitna.com` still refuses unconfigured DB or redirects to `/sign-in` / `/choose` when DB is present, and `GET /fr` / `GET /en` on `sidr.manbitna.com` return `404 Not Found`.

Also verify demo root entrance remains untouched:

```sh
cargo test -p app --features demo --test demo_absent
```

## 3. Check static JS compressed budget

```sh
tmpdir="$(mktemp -d)"
bash tools/deploy/build-static.sh "$tmpdir"
gzip -c "$tmpdir/static/js/vitrine.js" | wc -c
rm -rf "$tmpdir"
```

Expected: compressed `vitrine.js` is well below `5120` bytes (`5 KB`, inside the `30 KB` constitutional ceiling).

## 4. Visual and interactive browser check across viewports, themes and languages

Start the local server (non-demo build):

```sh
cargo run -p devserver
```

Open `http://localhost:8787/` (and `/fr`, `/en`) and verify:
1. Hero shows the Arabic Sidr-highlighted heading, direct demo button (`https://demo.manbitna.com`), `mailto:contact@manbitna.com` button, and director dashboard overlapped by the parent's iPhone 30-Juz map (`<= 600px` shows the iPhone map alone), followed immediately by «يوم في منبتنا» with no checkmark strip and no `.review` bar.
2. All 4 Day tabs, 4 Progress tabs, 4 Comms tabs, 5 Mobile roles, `iPhone`/`Android` toggle, and 8 School Colour palettes switch cleanly by pointer and keyboard (`ArrowLeft`/`ArrowRight`/`Home`/`End`), keeping focus on the active tab.
3. Today and Tuition previews show search, applicable `من`/`إلى` date labels + calendar icons (blank dates), narrowed dropdowns and Print on one row; Conversations previews show `الكل`, `الخاصة`, `المجموعات`, `النقاشات` on one line, both inline and when enlarged in `<dialog id="zoom">`.
4. Light/dark toggle swaps page surfaces, preview filter bars and `-light.webp`/`-dark.webp` screenshots cleanly and persists across `/`, `/fr` and `/en`.
5. Across `320px`, `390px`, `768px`, `1024px` and `1440px`, horizontal overflow is `0px`, mobile `☰` menu opens and closes cleanly at `<= 1100px`, and `0` CSP or console errors occur.
