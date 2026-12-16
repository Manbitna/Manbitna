//! A receipt as a printable document (feature 006 receipts milestone; research R15 to R17).
//!
//! [`view`] turns a stored receipt into the strings the page prints. Everything that can change after
//! issue comes from the receipt's frozen `identity` (the school's name, address, logo, legal
//! identifiers, digits, month names, currency, language); amounts and dates come from the ledger rows
//! the receipt points to. So a copy printed next year still shows the group and the address of the
//! day it was issued, in the digits of that day.

use db::context::SchoolContext;
use db::tuition::receipts::{Receipt, ReceiptLine};
use domain::amount_words::amount_in_words;
use i18n::{Args, Lang, Translator};

use crate::page::logo_path;
use crate::render::{SchoolFormat, amount_text};
use crate::ui::Detail;
use arabic::bidi::lrm_after_digit_groups;
use arabic::digits::{DigitSystem, format_padded, localise_digits};

/// One line of a multi-line receipt.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LineView {
    pub pupil: String,
    /// Empty when the group is unknown: the field is left out, never guessed.
    pub group: String,
    /// «حقوق التمدرس لشهر نوفمبر 2026», or the charge's own description and period.
    pub charge: String,
    pub amount: String,
}

/// One printable A5 landscape sheet: one per student (plus one for unapplied credit if any),
/// always following the approved single-student receipt design.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SheetView {
    /// Empty for an unapplied-credit sheet.
    pub pupil: String,
    /// Empty when the group is unknown or for an unapplied-credit sheet.
    pub group: String,
    /// Regular-weight label («حقوق التمدرس لشهر») when all lines are monthly tuition; empty otherwise.
    pub charge_label: String,
    /// Month(s) («أكتوبر 2026 · نوفمبر 2026»), other charge description, or unapplied credit label.
    pub charge: String,
    pub amount: String,
    /// Empty when the language or currency has no words.
    pub words: String,
    /// Receipt number for this sheet (with `1/2`, `2/2` suffix when a payment prints multiple sheets).
    pub number: String,
    /// True for an unapplied-credit sheet.
    pub is_credit: bool,
}

/// What the receipt page prints. Every value is formatted for the receipt's own language and digits.
#[derive(Clone, Debug, Default)]
pub struct ReceiptView {
    pub lang: &'static str,
    pub dir: &'static str,
    pub title: String,
    pub school_name: String,
    pub logo_url: String,
    pub address: String,
    pub contact: Vec<Detail>,
    pub legal: Vec<Detail>,
    pub number_label: String,
    pub number: String,
    /// «نسخة», and the reversal mark: a word in a frame, so it survives a black-and-white printer.
    pub marks: Vec<String>,
    /// «حلّ محلّه الوصل رقم …», under the reversal mark.
    pub replaced_by: String,
    pub pupil_label: String,
    pub group_label: String,
    pub received_from_label: String,
    pub payer: String,
    /// One pupil, one charge, no credit: the layout of the approved sample.
    pub single: bool,
    pub lines: Vec<LineView>,
    /// One approved A5 landscape sheet per student (and one for unapplied credit when > 0).
    pub sheets: Vec<SheetView>,
    pub col_pupil: String,
    pub col_charge: String,
    pub col_amount: String,
    pub caption: String,
    pub credit_label: String,
    /// Empty when the payment left no credit.
    pub credit: String,
    pub amount_label: String,
    pub amount: String,
    pub words_label: String,
    /// Empty when the language or the currency has no words (research R18).
    pub words: String,
    pub date_label: String,
    pub date: String,
    pub method_label: String,
    pub method: String,
    pub reference_label: String,
    pub reference: String,
    pub signature_label: String,
    pub endorsement: String,
}

fn text(v: &serde_json::Value, key: &str) -> String {
    v.get(key)
        .and_then(|x| x.as_str())
        .map(str::trim)
        .unwrap_or_default()
        .to_string()
}

/// The charge as the receipt words it: tuition of a month by its month, anything else by its own
/// description, with its period when it has one.
fn charge_text(l: &ReceiptLine, fmt: &SchoolFormat, tr: &Translator) -> String {
    use chrono::Datelike;
    let month = l
        .period_month
        .map(|d| (fmt.month_name(d.month()), fmt.digits(&d.year().to_string())));
    match (l.kind.as_str(), month) {
        ("tuition", Some((month, year))) => tr.t_args(
            "receipt-tuition-month",
            &Args::new().str("month", &month).str("year", &year),
        ),
        (_, Some((month, year))) => format!("{} · {month} {year}", l.description),
        (_, None) => l.description.clone(),
    }
}

/// The page's content for `r`. `school` is the viewer's school (its timezone and calendar display);
/// `copy` marks the document as a copy (everything but the first desk print).
pub fn view(r: &Receipt, school: &SchoolContext, copy: bool) -> ReceiptView {
    let id = &r.identity;
    let lang = Lang::parse(&text(id, "language")).unwrap_or(Lang::DEFAULT);
    let digits = DigitSystem::from_code(&text(id, "digit_system")).unwrap_or(DigitSystem::Latn);
    let tr = Translator::new(lang, digits);
    let minor_units = id
        .get("currency_minor_units")
        .and_then(|x| x.as_i64())
        .unwrap_or(2)
        .clamp(0, 4) as u8;
    let currency = text(id, "currency");
    // The school as it was: its digits, month names and currency; the viewer's calendar display.
    let mut as_issued = school.clone();
    as_issued.digit_system = digits.code().to_string();
    as_issued.month_names = text(id, "month_names");
    as_issued.currency = currency.clone();
    as_issued.currency_minor_units = i16::from(minor_units);
    let fmt = SchoolFormat::new(&as_issued, tr);
    let scale = 10i64.pow(u32::from(minor_units));
    let money = |v: i64| {
        // Whole amounts print without trailing `.00` (e.g. «8 500 د.ج»); fractional amounts keep their decimals.
        let (val, units) = if minor_units > 0 && v % scale == 0 {
            (v / scale, 0)
        } else {
            (v, minor_units)
        };
        lrm_after_digit_groups(&amount_text(val, units, digits, &currency, &tr))
    };

    let name_ar = text(id, "name_ar");
    let name_latin = text(id, "name_latin");
    let school_name = if lang == Lang::Ar || name_latin.is_empty() {
        name_ar
    } else {
        name_latin
    };
    let ltr = |v: &str| lrm_after_digit_groups(&localise_digits(v, digits));
    let mut contact = Vec::new();
    let (phone, email) = (text(id, "phone"), text(id, "email"));
    if !phone.is_empty() {
        contact.push(Detail {
            label: tr.t("receipt-phone"),
            value: ltr(&phone),
            ltr: true,
        });
    }
    if !email.is_empty() {
        contact.push(Detail {
            label: tr.t("receipt-email"),
            value: email,
            ltr: true,
        });
    }
    let legal = id
        .get("legal_identifiers")
        .and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .map(|e| Detail {
                    label: text(e, "label"),
                    value: ltr(&text(e, "value")),
                    ltr: true,
                })
                .collect()
        })
        .unwrap_or_default();

    let mut marks = Vec::new();
    let mut replaced_by = String::new();
    let _ = copy;
    if let Some(on) = r.reversed_on {
        marks.push(tr.t_args(
            "receipt-reversed-on",
            &Args::new().str("date", &fmt.date(on)),
        ));
        if let Some(n) = r.replacement_number {
            let number = format_padded(n as u64, 4, digits);
            replaced_by = tr.t_args("receipt-replaced-by", &Args::new().str("number", &number));
        }
    }

    let format_words = |amt: i64| -> String {
        if lang == Lang::Ar {
            amount_in_words(amt, minor_units, &currency)
                .map(|w| tr.t_args("receipt-words-phrase", &Args::new().str("words", &w)))
                .unwrap_or_default()
        } else {
            String::new()
        }
    };
    let lines: Vec<LineView> = r
        .lines
        .iter()
        .map(|l| LineView {
            pupil: l.student_name.clone(),
            group: l.group_name.clone().unwrap_or_default(),
            charge: charge_text(l, &fmt, &tr),
            amount: money(l.amount),
        })
        .collect();
    let number = lrm_after_digit_groups(&format_padded(r.number as u64, 4, digits));
    let words = format_words(r.amount);

    let mut sheets = Vec::new();
    if !r.lines.is_empty() {
        let pupil = r.lines[0].student_name.clone();
        let group = r
            .lines
            .iter()
            .find_map(|l| l.group_name.clone())
            .unwrap_or_default();
        let all_monthly_tuition = r
            .lines
            .iter()
            .all(|l| l.kind == "tuition" && l.period_month.is_some());
        let (charge_label, charge) = if all_monthly_tuition {
            use chrono::Datelike;
            let months: Vec<String> = r
                .lines
                .iter()
                .filter_map(|l| l.period_month)
                .map(|d| {
                    format!(
                        "{} {}",
                        fmt.month_name(d.month()),
                        fmt.digits(&d.year().to_string())
                    )
                })
                .collect();
            (tr.t("receipt-tuition-month-label"), months.join(" · "))
        } else {
            (
                String::new(),
                r.lines
                    .iter()
                    .map(|l| charge_text(l, &fmt, &tr))
                    .collect::<Vec<_>>()
                    .join(" · "),
            )
        };
        sheets.push(SheetView {
            pupil,
            group,
            charge_label,
            charge,
            amount: money(r.amount),
            words: words.clone(),
            number: number.clone(),
            is_credit: false,
        });
    } else {
        sheets.push(SheetView {
            pupil: String::new(),
            group: String::new(),
            charge_label: String::new(),
            charge: tr.t("receipt-credit"),
            amount: money(r.amount),
            words: words.clone(),
            number: number.clone(),
            is_credit: true,
        });
    }
    ReceiptView {
        lang: lang.code(),
        dir: lang.dir(),
        title: tr.t_args("receipt-title", &Args::new().str("number", &number)),
        school_name,
        logo_url: logo_path(Some(text(id, "logo_object_key").as_str()).filter(|k| !k.is_empty())),
        address: text(id, "address"),
        contact,
        legal,
        number_label: tr.t("receipt-number"),
        number,
        marks,
        replaced_by,
        pupil_label: tr.t("receipt-pupil"),
        group_label: tr.t("receipt-group"),
        received_from_label: tr.t("receipt-received-from"),
        payer: r.payer_name.clone(),
        single: lines.len() == 1 && r.credit_amount == 0,
        lines,
        sheets,
        col_pupil: tr.t("receipt-col-pupil"),
        col_charge: tr.t("receipt-col-charge"),
        col_amount: tr.t("receipt-col-amount"),
        caption: tr.t("receipt-caption"),
        credit_label: tr.t("receipt-credit"),
        credit: if r.credit_amount > 0 {
            money(r.credit_amount)
        } else {
            String::new()
        },
        amount_label: tr.t("receipt-amount-paid"),
        amount: money(r.amount),
        words_label: tr.t("receipt-amount-words"),
        words,
        date_label: tr.t("receipt-payment-date"),
        date: fmt.date(r.received_on),
        method_label: tr.t("receipt-payment-method"),
        method: tr.t(&format!("tuition-method-{}", r.method)),
        reference_label: tr.t("receipt-reference"),
        reference: r.reference.clone().unwrap_or_default(),
        signature_label: tr.t("receipt-signature"),
        endorsement: tr.t("receipt-endorsement"),
    }
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;
    use serde_json::json;
    use uuid::Uuid;

    use super::*;

    fn school() -> SchoolContext {
        SchoolContext {
            slug: "sidr".into(),
            status: "active".into(),
            name_ar: "مدرسة السدر".into(),
            name_latin: None,
            timezone: "Africa/Algiers".into(),
            today: NaiveDate::from_ymd_opt(2026, 12, 15).unwrap(),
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

    fn receipt(digits: &str) -> Receipt {
        Receipt {
            id: Uuid::nil(),
            payment_id: Uuid::nil(),
            number: 7,
            payer_name: "كريم بن علي".into(),
            credit_amount: 0,
            backfilled: false,
            issued_at: chrono::Utc::now(),
            identity: json!({
                "name_ar": "مدرسة السدر", "name_latin": "Ecole Sidr", "address": "حي الأمل، الجزائر",
                "phone": "0555 12 34 56", "email": null, "logo_object_key": null,
                "digit_system": digits, "month_names": "maghreb", "currency": "DZD",
                "currency_minor_units": 2, "language": "ar",
                "legal_identifiers": [{"label": "الرقم الجبائي", "value": "000123456789012"}]
            }),
            received_on: NaiveDate::from_ymd_opt(2026, 12, 3).unwrap(),
            method: "cash".into(),
            reference: None,
            amount: 850_000,
            reversed_on: None,
            replacement_number: None,
            lines: vec![ReceiptLine {
                student_name: "أمين بن علي".into(),
                group_name: Some("البراعم 2".into()),
                description: "رسوم شهر نوفمبر".into(),
                kind: "tuition".into(),
                period_month: NaiveDate::from_ymd_opt(2026, 11, 1),
                amount: 850_000,
            }],
        }
    }

    #[test]
    fn the_single_month_example_of_the_spec() {
        // US2 scenario 5: the charged month, the pupil and group, the figures and words, the December date.
        let v = view(&receipt("latn"), &school(), false);
        assert!(v.single);
        assert_eq!(v.lines[0].charge, "حقوق التمدرس لشهر نوفمبر 2026");
        assert_eq!(v.lines[0].pupil, "أمين بن علي");
        assert_eq!(v.lines[0].group, "البراعم 2");
        assert_eq!(v.words, "ثمانية آلاف وخمسمائة دينار جزائري فقط لا غير");
        assert!(
            v.amount.contains('8') && v.amount.contains("500") && !v.amount.contains(".00"),
            "{}",
            v.amount
        );
        assert_eq!(v.date, "3 ديسمبر 2026");
        assert_eq!(v.number, "0007");
        assert!(v.marks.is_empty() && v.credit.is_empty());
        assert_eq!(v.legal.len(), 1);
        assert_eq!(v.school_name, "مدرسة السدر");
    }

    #[test]
    fn a_school_with_arabic_indic_digits_keeps_them() {
        let v = view(&receipt("arab"), &school(), false);
        assert_eq!(v.number, "٠٠٠٧");
        assert_eq!(v.date, "٣ ديسمبر ٢٠٢٦");
        assert_eq!(v.lines[0].charge, "حقوق التمدرس لشهر نوفمبر ٢٠٢٦");
    }

    #[test]
    fn a_reversal_marks_the_receipt_and_names_its_replacement() {
        let mut r = receipt("latn");
        r.reversed_on = NaiveDate::from_ymd_opt(2026, 12, 9);
        r.replacement_number = Some(8);
        let v = view(&r, &school(), true);
        assert_eq!(v.marks.len(), 1);
        assert!(v.marks[0].contains("9 ديسمبر 2026"), "{:?}", v.marks);
        assert!(v.replaced_by.contains("0008"), "{}", v.replaced_by);
        // Non-reversed receipts carry no copy badge.
        let mut old = receipt("latn");
        old.backfilled = true;
        assert!(view(&old, &school(), false).marks.is_empty());
    }

    #[test]
    fn split_payment_lists_each_pupil_and_shows_credit_apart() {
        // US2 scenario 6: 9,000 DA, 5,000 and 3,500 on two siblings, 500 left as credit.
        let mut r = receipt("latn");
        r.amount = 900_000;
        r.credit_amount = 50_000;
        r.lines = vec![
            ReceiptLine {
                amount: 500_000,
                ..r.lines[0].clone()
            },
            ReceiptLine {
                student_name: "ليلى بن علي".into(),
                group_name: None,
                description: "رسوم شهر نوفمبر".into(),
                kind: "tuition".into(),
                period_month: NaiveDate::from_ymd_opt(2026, 11, 1),
                amount: 350_000,
            },
        ];
        let v = view(&r, &school(), false);
        assert!(!v.single);
        assert_eq!(v.lines.len(), 2);
        assert_eq!(v.lines[1].group, "", "an unknown group is left out");
        assert!(!v.credit.is_empty());
        assert_eq!(v.words, "تسعة آلاف دينار جزائري فقط لا غير");
    }

    #[test]
    fn another_kind_of_charge_uses_its_own_description_and_a_credit_only_receipt_has_no_lines() {
        let mut r = receipt("latn");
        r.lines[0].kind = "other".into();
        r.lines[0].description = "النقل المدرسي".into();
        assert_eq!(
            view(&r, &school(), false).lines[0].charge,
            "النقل المدرسي · نوفمبر 2026"
        );
        r.lines[0].period_month = None;
        assert_eq!(view(&r, &school(), false).lines[0].charge, "النقل المدرسي");
        r.lines.clear();
        r.credit_amount = r.amount;
        let v = view(&r, &school(), false);
        assert!(!v.single && v.lines.is_empty() && !v.credit.is_empty());
    }
}
