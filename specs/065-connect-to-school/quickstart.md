# Quickstart Validation: Connect to Your School (065)

Use these targeted checks to validate the feature against [spec.md](./spec.md), [data-model.md](./data-model.md), and [contracts/web-routes.md](./contracts/web-routes.md).

## 1. Automated Checks (No Database Required)

```sh
cargo run -p i18n-export && cargo test -p i18n
cargo run -p tokens && cargo run -p tokens -- check && cargo run -p tokens -- parity
/Users/nidhal.dogga/.npm/_npx/1d027048c03b75de/node_modules/.bin/stylelint "static/css/**/*.css"
cargo test -p app --lib invalid_log
cargo test -p app --test vitrine --test connect --test demo_absent
cargo check -p app --features demo
cargo test -p access-tests --no-run
```

Expected: all commands exit `0`, zero unresolved Fluent keys, zero stylelint errors, CSS budget within limit, `ticket` and `grant` redacted in `invalid_log`, zero warnings in demo build.

## 2. Database Access Tests (Requires Postgres / CI)

With `DATABASE_URL_OWNER` pointing at a throwaway Postgres instance:

```sh
MANBITNA_REQUIRE_DB=1 cargo test -p access-tests --test access -- connect:: request_context:: demo_functions:: tenant_isolation::
```

Expected: all pass, including:
- `manbitna_app` denied direct access to `public.connect_handoffs`.
- `APP_CALLABLE_FUNCTIONS` matches the three new SQL functions.
- Zero-enumeration / attempt lock at 5 wrong codes.
- Single-use grant exchange and cross-school ticket rejection.
- Ended membership and expired ticket rejection.

## 3. Manual End-to-End Scenarios (Devserver / Staging)

1. Open `manbitna.com` (`/`), `/fr`, and `/en` at `1440 px` and `390 px` in light and dark themes. Confirm:
   - Header shows «الدخول إلى مدرستي» with school icon and no repeated «جرّب منبتنا» button.
   - Phone header shows compact «مدرستي» with school icon beside `☰`; drawer shows the full link.
   - Footer member banner links to `/connect` in the active language.
2. Submit an unknown email on `/connect`, then a known single-school email: confirm identical redirect and wording.
3. Enter Arabic-Indic digits for the six-digit code: confirm handoff page posts to `https://{slug}.manbitna.com/connect/enter`, sets `__Host-mb_session` only on the school subdomain (zero cookies on `manbitna.com`), and lands on the school home (or `/choose` if multiple roles in that school).
4. Repeat with a two-school account: confirm school chooser renders with palette marks, roles, and hosts, and picking a school lands signed in on that school only.
5. Repeat with an account holding no active role: confirm empty state with no session cookie and no mention of `/ops/`.
