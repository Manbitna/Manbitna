//! `/design/components/<group>` routes for the attendance, navigation, content, messages and
//! feedback groups (feature 009 T049-T053, T063): status codes, switches and the markup contract
//! of each component (semantic HTML, shape and word, required reason, no hard-coded words).

use app::{Config, router};
use askama::Template;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use tower::ServiceExt;

async fn get(config: Config, uri: &str) -> (StatusCode, String) {
    let res = router(config)
        .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = res.status();
    let body = res.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8(body.to_vec()).unwrap())
}

fn on() -> Config {
    Config {
        design_reference: true,
        ..Config::default()
    }
}

const GROUPS: [&str; 6] = [
    "attendance",
    "navigation",
    "content",
    "messages",
    "feedback",
    "document",
];

async fn page(group: &str) -> String {
    let (status, html) = get(on(), &format!("/design/components/{group}")).await;
    assert_eq!(status, StatusCode::OK, "{group}");
    html
}

#[tokio::test]
async fn every_group_page_is_arabic_rtl() {
    for g in GROUPS {
        let html = page(g).await;
        assert!(html.contains(r#"lang="ar" dir="rtl""#), "{g}");
    }
}

#[tokio::test]
async fn pages_are_not_served_in_production() {
    for g in GROUPS {
        let (status, _) = get(Config::default(), &format!("/design/components/{g}")).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{g}");
    }
}

#[tokio::test]
async fn switches_apply_and_invalid_ones_answer_400() {
    for g in GROUPS {
        let (status, html) = get(
            on(),
            &format!("/design/components/{g}?palette=layl&style=waha&theme=dark"),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{g}");
        assert!(
            html.contains(r#"data-palette="layl" data-style="waha" data-theme="dark""#),
            "{g}"
        );
        let (bad, _) = get(on(), &format!("/design/components/{g}?palette=nope")).await;
        assert_eq!(bad, StatusCode::BAD_REQUEST, "{g}");
    }
}

#[tokio::test]
async fn attendance_is_a_radio_group_with_shape_and_word_per_mark() {
    let html = page("attendance").await;
    // Seven pupils, four radios each.
    assert_eq!(html.matches(r#"type="radio""#).count(), 28);
    assert_eq!(html.matches("<fieldset").count(), 7);
    for (status, shape, word) in [
        ("present", "#i-check", "حاضر"),
        ("absent", "#i-x", "غائب"),
        ("late", "#i-clock", "متأخر"),
        ("excused", "#i-circle-minus", "بعذر"),
    ] {
        assert!(
            html.contains(&format!(r#"data-status="{status}""#)),
            "{status}"
        );
        assert!(
            html.contains(&format!(
                r##"<use href="{shape}"/></svg><span class="att-word">{word}</span>"##
            )),
            "{status}: shape then word"
        );
    }
    // Accessible name of the group, the disabled register and the bulk action.
    assert!(html.contains("<legend class=\"visually-hidden\">يوسف حداد، الحضور: غائب</legend>"));
    assert!(html.contains("<fieldset class=\"att\" disabled>"));
    assert!(html.contains("data-attendance-rest"));
    assert!(html.contains("الباقون حاضرون"));
    // The unmarked pupil has no checked radio; the marked ones have exactly one (five marked rows).
    assert_eq!(html.matches(" checked>").count(), 5);
}

#[tokio::test]
async fn status_chips_always_carry_a_word_and_a_shape() {
    let html = page("content").await;
    for (kind, shape, word) in [
        ("present", "#i-check", "حاضر"),
        ("absent", "#i-x", "غائب"),
        ("late", "#i-clock", "متأخر"),
        ("excused", "#i-circle-minus", "غياب بعذر"),
        ("unmarked", "#i-circle-dashed", "لم يُسجَّل"),
    ] {
        let want = format!(
            r##"<span class="chip" data-kind="{kind}"><svg class="icon chip-icon" aria-hidden="true"><use href="{shape}"/></svg><span>{word}</span></span>"##
        );
        assert!(html.contains(&want), "{kind}");
    }
}

#[test]
fn record_count_chips_isolate_school_digits_and_neutral_icons_are_optional() {
    #[derive(Template)]
    #[template(
        source = "{% import \"components/content.html\" as content %}{{ content::status(\"late\", \"متأخر\", \"\", \"٢\") }}{{ content::status(\"neutral\", \"أُرسل\", \"mail\") }}",
        ext = "html"
    )]
    struct Chips;
    let html = Chips.render().unwrap();
    assert!(html.contains("<bdi>٢</bdi>"));
    assert!(html.contains("#i-clock"));
    assert!(html.contains("#i-mail"));
    assert!(html.contains("متأخر"));
    assert!(html.contains("أُرسل"));
}

#[tokio::test]
async fn table_has_sortable_headers_and_a_list_fallback() {
    let html = page("content").await;
    assert!(html.contains(r#"aria-sort="ascending""#));
    assert!(html.contains(r#"aria-sort="none""#));
    assert!(html.contains(r#"<th scope="col""#));
    assert!(html.contains(r#"class="rows table-list""#));
    // Numbers and IDs are left-to-right isolates.
    assert!(html.contains(r#"<bdi class="ltr">S-2041</bdi>"#));
}

#[tokio::test]
async fn dialog_requires_a_reason_of_three_characters() {
    let html = page("feedback").await;
    assert!(html.contains("<dialog class=\"dialog\" id=\"dlg-reason\""));
    assert!(html.contains(r#"required minlength="3""#));
    assert!(html.contains("data-reason"));
    assert!(html.contains("data-confirm"));
    // Cancel closes without JavaScript; the trigger uses the native invoker.
    assert!(html.contains(r#"formmethod="dialog""#));
    assert!(html.contains(r#"command="show-modal" commandfor="dlg-reason""#));
    // The plain confirmation has no reason field.
    let plain = html.split("id=\"dlg-reason\"").next().unwrap();
    assert!(!plain.contains("dlg-confirm-reason"));
}

#[tokio::test]
async fn banners_toast_region_and_sync_states() {
    let html = page("feedback").await;
    assert!(html.contains(r#"role="alert""#));
    assert!(html.contains(r#"aria-live="polite""#));
    for state in ["saved_local", "sending", "sent", "failed"] {
        assert!(
            html.contains(&format!(r#"data-state="{state}""#)),
            "{state}"
        );
    }
    assert!(html.contains("<dialog class=\"sheet\" id=\"sheet-demo\""));
}

#[tokio::test]
async fn navigation_marks_the_current_item_and_labels_icon_buttons() {
    let html = page("navigation").await;
    assert!(html.contains(r#"aria-current="page""#));
    assert!(html.contains(r#"role="tablist""#));
    assert!(html.contains(r#"aria-selected="true""#));
    assert!(html.contains(r#"aria-label="الرسائل، 3 غير مقروءة""#));
    assert!(html.contains(r#"aria-label="رجوع""#));
    assert!(html.contains(r#"class="side-nav""#));
    assert!(html.contains(r#"class="bottom-bar""#));
}

#[test]
fn action_components_keep_legacy_calls_and_render_labelled_sheets() {
    #[derive(Template)]
    #[template(
        source = r#"{% import "components/navigation.html" as nav %}
{% import "components/feedback.html" as fb %}
{{ nav::header_band("Title", "", actions, true) }}
{% call fb::sheet("action", "Add", "Close", "action", true) %}<form></form>{% endcall %}
{% call fb::sheet("legacy", "Legacy", "Close") %}<p></p>{% endcall %}"#,
        ext = "html"
    )]
    struct Components {
        actions: Vec<app::ui::HeaderAction>,
    }
    let html = Components {
        actions: vec![app::ui::HeaderAction {
            href: "#action".into(),
            icon: "plus".into(),
            label: "Add".into(),
        }],
    }
    .render()
    .unwrap();
    assert!(html.contains(r##"href="#action" data-sheet-open aria-haspopup="dialog""##));
    assert!(html.contains("</svg><span>Add</span>"));
    assert!(
        html.contains(
            r#"class="sheet action-sheet" id="action" aria-labelledby="action-title" open"#
        )
    );
    assert!(html.contains(r#"class="sheet" id="legacy" aria-labelledby="legacy-title">"#));
}

#[tokio::test]
async fn notices_show_the_acknowledgement_block_in_each_state() {
    let html = page("messages").await;
    assert!(html.contains("تأكيد الاطّلاع"));
    assert!(html.contains("ردّ خاص"));
    assert!(html.contains("اطّلعت في 14 نوفمبر 08:42"));
    assert!(html.contains("عُدّل في 14 نوفمبر 07:50"));
    // Message text follows its own direction; the composer has a label and a send button name.
    assert!(html.contains(r#"dir="auto">Merci beaucoup"#));
    assert!(html.contains(r#"aria-label="إرسال""#));
    assert!(html.contains(r#"for="composer-body""#));
}

// --- #32 printable document (T079) ---------------------------------------------------------------

#[tokio::test]
async fn the_layout_links_the_print_stylesheet_for_print_only() {
    let html = page("document").await;
    assert!(html.contains(r#"<link rel="stylesheet" href="/css/print.css" media="print">"#));
}

#[tokio::test]
async fn the_document_marks_the_reprint_and_isolates_numbers_in_their_digit_system() {
    let html = page("document").await;
    // Two receipts: the Sidr original (A4, Western digits) and the Nour reprint (A5, Arabic-Indic).
    assert_eq!(html.matches(r#"<article class="doc""#).count(), 2);
    assert_eq!(
        html.matches(r#"class="doc-reprint""#).count(),
        1,
        "only the reprint is marked"
    );
    assert!(html.contains(r#"data-size="a4""#) && html.contains(r#"data-size="a5""#));
    assert!(html.contains(r#"<bdi class="ltr">R-2026-000142</bdi>"#));
    // Arabic-Indic digit groups carry the LRM of crates/arabic: "+٢١٣‎ ٥٥٥‎ ٠٤‎ ٠٥‎ ٠٦".
    assert!(html.contains("+٢١٣\u{200E} ٥٥٥\u{200E} ٠٤\u{200E} ٠٥\u{200E} ٠٦"));
    // The document has no interactive control of its own.
    let doc = &html[html.find(r#"<article class="doc""#).unwrap()..];
    assert!(!doc.contains("<button") && !doc.contains("<input") && !doc.contains("<select"));
}
