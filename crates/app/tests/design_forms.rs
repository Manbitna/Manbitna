//! `/design` component pages for brand, actions, inputs, choices, date, branding and the school
//! look (feature 009 T031, T033, T035, T040-T048, T063): routes, switches and the markup that
//! carries the contract (ARIA, direction, mirrored icons, no hard-coded words in macros).

use app::{Config, router};
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use tower::ServiceExt;

fn on() -> Config {
    Config {
        design_reference: true,
        ..Config::default()
    }
}

async fn get(uri: &str) -> (StatusCode, String) {
    let res = router(on())
        .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = res.status();
    let body = res.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8(body.to_vec()).unwrap())
}

const PAGES: [&str; 7] = [
    "/design/school",
    "/design/components/brand",
    "/design/components/actions",
    "/design/components/inputs",
    "/design/components/choices",
    "/design/components/date",
    "/design/components/branding",
];

#[tokio::test]
async fn every_page_renders_arabic_rtl_and_takes_the_switches() {
    for page in PAGES {
        let (status, html) = get(page).await;
        assert_eq!(status, StatusCode::OK, "{page}");
        assert!(html.contains(r#"lang="ar" dir="rtl""#), "{page}");
        assert!(
            !html.contains("data-palette="),
            "{page}: ink outside a school"
        );
        let (status, html) = get(&format!("{page}?palette=nour&style=waha&theme=dark")).await;
        assert_eq!(status, StatusCode::OK, "{page}");
        assert!(
            html.contains(r#"data-palette="nour" data-style="waha" data-theme="dark""#),
            "{page}"
        );
        let (status, _) = get(&format!("{page}?palette=nope")).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{page}");
    }
}

#[tokio::test]
async fn pages_are_not_served_in_production() {
    for page in PAGES {
        let res = router(Config::default())
            .oneshot(Request::builder().uri(page).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::NOT_FOUND, "{page}");
    }
}

#[tokio::test]
async fn buttons_expose_state_with_aria() {
    let (_, html) = get("/design/components/actions").await;
    assert!(html.contains(r#"aria-busy="true""#), "loading");
    assert!(
        html.contains(r#"aria-disabled="true""#),
        "discoverable disabled"
    );
    assert!(html.contains(" disabled>"), "native disabled");
    // Every icon button has an accessible name and a hidden icon.
    assert!(html.contains(r#"aria-label="إغلاق""#));
    assert!(html.contains(r#"aria-hidden="true" focusable="false""#));
}

#[tokio::test]
async fn only_directional_icons_are_mirrored() {
    let (_, html) = get("/design/components/actions").await;
    assert!(html.contains(r##"data-mirror="true"><use href="#i-arrow-left""##));
    assert!(html.contains(r##"data-mirror="true"><use href="#i-send""##));
    assert!(!html.contains(r##"data-mirror="true"><use href="#i-check""##));
    assert!(!html.contains(r##"data-mirror="true"><use href="#i-clock""##));
}

#[tokio::test]
async fn fields_link_label_help_and_error() {
    let (_, html) = get("/design/components/inputs").await;
    assert!(html.contains(r#"<label class="field-label" for="f_err">"#));
    assert!(html.contains(r#"id="f_err""#));
    assert!(html.contains(r#"aria-invalid="true" aria-describedby="f_err-error""#));
    assert!(html.contains(r#"id="f_err-error""#));
    assert!(html.contains(r#"aria-describedby="f_name-help""#));
    // Email, phone, ID and number fields are left to right.
    assert!(html.contains(
        r#"id="f_mail" name="f_mail" type="text" value="ahmed.benali@example.com" dir="ltr""#
    ));
    assert!(html.contains(r#"inputmode="email""#));
    assert!(html.contains(r#"data-digits="true""#));
    // The time kind is a native time input in 5-minute steps, left to right.
    assert!(
        html.contains(
            r#"id="f_time" name="f_time" type="time" value="08:30" step="300" dir="ltr""#
        )
    );
    // The text area follows its content.
    assert!(html.contains(r#"dir="auto""#));
}

#[tokio::test]
async fn code_input_is_one_numeric_field_with_six_boxes() {
    let (_, html) = get("/design/components/inputs").await;
    assert!(html.contains(r#"autocomplete="one-time-code" maxlength="6""#));
    assert!(html.contains(r#"inputmode="numeric""#));
    assert_eq!(
        html.matches("code-box\"").count(),
        4 * 6,
        "four specimens, six boxes each"
    );
    assert!(html.contains(r#"aria-label="رمز الدخول المكوّن من 6 أرقام""#));
    assert!(html.contains(r#"data-locked="true""#));
}

#[tokio::test]
async fn search_carries_the_debounced_htmx_trigger() {
    let (_, html) = get("/design/components/inputs").await;
    assert!(
        html.contains(r##"hx-trigger="input changed delay:250ms, search" hx-target="#results""##)
    );
    assert!(html.contains(r#"role="search""#));
}

#[tokio::test]
async fn file_picker_is_a_real_file_input_with_its_label_and_limits() {
    // #41: a real <input type="file"> with a label (works without the island), the accepted types
    // and the size limit as data for forms.js, and the server-side error linked to the input.
    let (_, html) = get("/design/components/inputs").await;
    assert!(html.contains(r#"<label class="field-label" for="fp_rest">"#));
    assert!(html.contains(
        r#"id="fp_rest" name="fp_rest" type="file" accept=".csv,text/csv" data-filepick="true""#
    ));
    assert!(html.contains(r#"data-max-bytes="2097152""#));
    assert!(html.contains(r#"data-type-error="#) && html.contains(r#"data-size-error="#));
    // The visible button is a second label of the same input.
    assert!(html.contains(r#"<label class="btn" data-variant="secondary" for="fp_rest">"#));
    assert!(html.contains(r#"aria-describedby="fp_rest-help""#));
    // States: chosen shows the name and size as LTR isolates; error links its message; disabled.
    assert!(html.contains(r#"data-state="chosen""#));
    assert!(html.contains(r#"<bdi class="ltr filepick-file">students-2026-term1.csv</bdi>"#));
    assert!(html.contains(r#"aria-invalid="true" aria-describedby="fp_err-help fp_err-error""#));
    assert!(html.contains(r#"id="fp_err-error" data-kind="error">"#));
    assert!(html.contains(r#"id="fp_rest-error" data-kind="error" hidden"#));
    assert!(html.contains(r#"id="fp_dis" name="fp_dis" type="file" accept=".csv,text/csv" data-filepick="true" data-digits-style="latn" disabled"#));
    assert_eq!(
        html.matches(r#"data-filepick="true""#).count(),
        5,
        "five specimens"
    );
}

#[tokio::test]
async fn choices_use_native_inputs_and_roles() {
    let (_, html) = get("/design/components/choices").await;
    assert!(html.contains(r#"type="checkbox" role="switch""#));
    assert!(html.contains(r#"data-indeterminate="true""#));
    assert!(html.contains(r#"<fieldset class="radios" role="radiogroup""#));
    assert!(html.contains(r#"<fieldset class="seg" role="radiogroup""#));
    assert!(html.contains(r#"type="radio""#));
}

#[tokio::test]
async fn date_picker_falls_back_to_a_native_input_and_carries_the_school_calendar() {
    let (_, html) = get("/design/components/date").await;
    assert!(html.contains(r#"type="date" value="2026-12-03""#));
    assert!(html.contains(r#"data-weekend="5,6" data-first-day="0" data-calendar="both" data-locale="ar-DZ" data-digits-style="latn""#));
    assert!(html.contains(r#"data-weekend="4,5" data-first-day="6" data-calendar="hijri" data-locale="ar-SA" data-digits-style="arab""#));
    assert!(html.contains(r#"name="d_range_to""#));
    assert!(html.contains("/js/date-picker.js"));
}

#[tokio::test]
async fn marks_keep_one_geometry_and_go_mono_below_24px() {
    let (_, html) = get("/design/components/brand").await;
    let book = "M7 13c9 0 17.2 4 23.5 10.1v5.1";
    assert!(html.matches(book).count() >= 10);
    assert!(html.contains(r#"data-kind="school" data-mono="true""#));
    assert!(html.contains(r#"class="lockup" data-kind="lockup_ar" data-size="40" dir="rtl""#));
    assert!(html.contains(r#"class="lockup" data-kind="lockup_lat" data-size="40" dir="ltr""#));
    assert!(html.contains(r#"src="/design/sample-logo.svg""#));
}

#[tokio::test]
async fn branding_picker_offers_the_catalog_and_marks_the_current_one() {
    let (_, html) = get("/design/components/branding?palette=nour&style=waha").await;
    for id in [
        "sidr", "nour", "zaytoun", "rumman", "bahr", "layl", "teen", "khuzama",
    ] {
        assert!(
            html.contains(&format!(r#"name="palette" value="{id}""#)),
            "{id}"
        );
    }
    assert!(html.contains(r#"value="nour" checked"#));
    // One offered style (Waha): no style choice yet (012 research R14).
    assert!(!html.contains(r#"type="radio" name="style""#));
    // No free colour or font entry.
    assert!(!html.contains(r#"type="color""#));
    assert!(!html.contains(r#"type="file""#));
}

#[tokio::test]
async fn school_look_page_has_the_probes_the_e2e_test_reads() {
    let (_, html) = get("/design/school?palette=sidr").await;
    for id in [
        "primary-button",
        "tab-selected",
        "unread-dot",
        "school-mark",
        "ink-button",
    ] {
        assert!(html.contains(&format!(r#"data-testid="{id}""#)), "{id}");
    }
}

#[test]
fn macros_hard_code_no_arabic_words() {
    // Constitution I: strings come from the caller. The macro files may mention Arabic only in
    // their comments (examples of what to pass), never in markup.
    for file in ["actions", "brand", "inputs", "choices", "date", "branding"] {
        let path = format!(
            "{}/templates/components/{file}.html",
            env!("CARGO_MANIFEST_DIR")
        );
        let src = std::fs::read_to_string(&path).unwrap();
        let mut rest = src.as_str();
        while !rest.is_empty() {
            match rest.find("{#") {
                Some(i) => {
                    check_no_arabic(&rest[..i], file);
                    match rest[i..].find("#}") {
                        Some(j) => rest = &rest[i + j + 2..],
                        None => break,
                    }
                }
                None => {
                    check_no_arabic(rest, file);
                    break;
                }
            }
        }
    }
}

fn check_no_arabic(code: &str, file: &str) {
    assert!(
        !code.chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c)),
        "{file}.html hard-codes Arabic outside a comment"
    );
}
