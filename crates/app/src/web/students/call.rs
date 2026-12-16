//! The call sheet (feature 002 T058; research R11; US2, FR-011, SC-004): who to call, which
//! relationship, the number before dialling, whether it is verified, and one `tel:` link.
//!
//! From the student record it takes two taps: the guardian's row, then the link. The sheet is a
//! native `<dialog class="sheet">` (009 #36); without JavaScript the guardian's row links to the
//! sheet's anchor and the `:target` rule of `students.css` shows it. The server **places and
//! records nothing** (the call goes out from the caller's own phone); feature 004 reuses the
//! partial `students/_call_sheet.html` and adds its own attributes to the link with [`CallSheet::attrs`].
//!
//! A [`CallSheet`] exists only for a guardian whose `contact` the access policy let through (a
//! holder of `contact_visibility`, in reach), so the markup is not emitted at all for anyone else.

use db::relationships::GuardianLinkView;
use domain::students::{Relationship, Sex};
use i18n::{Args, Translator};

use crate::page::display_name;

/// An attribute added to the dial link by the including page (for example 004's `data-attempt`).
/// The value is escaped when rendered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallAttr {
    pub name: String,
    pub value: String,
}

/// Everything the sheet and its opener show.
#[derive(Clone, Debug)]
pub struct CallSheet {
    /// The `id` of the `<dialog>`, also the anchor of the no-JavaScript fallback.
    pub id: String,
    pub title: String,
    /// "الأم — فاطمة بن علي": name and relationship, shown before the number.
    pub who: String,
    /// The number in the school's digit style, in national form; shown in a left-to-right isolate.
    pub number: String,
    /// `+213555112233`: the target of the `tel:` link.
    pub tel: String,
    pub verified: bool,
    pub verified_label: String,
    pub call_label: String,
    /// The accessible name of the opener: "الاتصال بـ…".
    pub open_aria: String,
    pub close_label: String,
    /// The anchor of the row the sheet belongs to, where the close link of the fallback goes.
    pub back: String,
    pub attrs: Vec<CallAttr>,
}

/// The sheet of one linked guardian, or `None` when the caller got no contact data or the guardian
/// has no number.
pub fn call_sheet(
    tr: Translator,
    sex: Sex,
    region: &str,
    g: &GuardianLinkView,
) -> Option<CallSheet> {
    let number = g.contact.as_ref()?.number.as_ref()?;
    let name = display_name(g.name_ar.as_deref(), g.name_latin.as_deref());
    let gender = if sex.is_female() {
        i18n::Gender::Female
    } else {
        i18n::Gender::Male
    };
    let relationship = tr.t_args(
        Relationship::parse(&g.relationship)
            .map_or("relationship-other", Relationship::message_key),
        &Args::new().gender(gender),
    );
    let verified = number.verified_at.is_some();
    Some(CallSheet {
        id: format!("call-{}", g.guardian_id),
        title: tr.t("call-sheet-title"),
        who: tr.t_args(
            "call-sheet-who",
            &Args::new()
                .str("relationship", relationship)
                .str("name", name.clone()),
        ),
        number: arabic::digits::localise_digits(
            &domain::phone::display(&number.number_e164, region),
            tr.digits,
        ),
        tel: number.number_e164.clone(),
        verified,
        verified_label: tr.t(if verified {
            "verified-chip-verified"
        } else {
            "verified-chip-unverified"
        }),
        call_label: tr.t("call-action"),
        open_aria: tr.t_args("call-action-aria", &Args::new().str("name", name)),
        close_label: tr.t("call-sheet-close"),
        back: format!("guardian-{}", g.guardian_id),
        attrs: Vec::new(),
    })
}
