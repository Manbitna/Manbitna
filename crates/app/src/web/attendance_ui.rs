//! View helpers shared by the attendance pages of feature 004 (T037; research R5; web-routes.md
//! "Conventions specific to 004"): the wording of the four marks, with the school's own renaming.
//!
//! Every page and fragment that shows a mark takes its words from here, so the register control (#14), the
//! status chips (#24), the call sheet and the family view all say the same thing, and a school that
//! renames «غائب» to its own word changes it everywhere at once (FR-013). The meaning of a mark never
//! changes with its wording.

use domain::attendance::{Label, Mark, MarkLabels};
use i18n::Translator;

use crate::ui::AttendanceWords;

/// The words of one mark: the school's own text when it renamed the mark, else the Fluent message
/// (`mark-present`, `mark-absent`, `mark-late`, `mark-excused`).
pub fn mark_label(tr: &Translator, labels: &MarkLabels, mark: Mark) -> String {
    match labels.label(mark) {
        Label::Custom(text) => text.to_string(),
        Label::Standard(key) => tr.t(key),
    }
}

/// The words of the attendance control #14. The control's `excused` segment is the short word (بعذر)
/// unless the school renamed the mark, in which case its own word is used there too; the status chip and
/// every other place use [`mark_label`].
pub fn attendance_words(tr: &Translator, labels: &MarkLabels) -> AttendanceWords {
    let short_excused = match labels.label(Mark::Excused) {
        Label::Custom(text) => text.to_string(),
        Label::Standard(_) => tr.t("mark-excused-short"),
    };
    AttendanceWords {
        present: mark_label(tr, labels, Mark::Present),
        absent: mark_label(tr, labels, Mark::Absent),
        late: mark_label(tr, labels, Mark::Late),
        excused: short_excused,
        unmarked: tr.t("mark-unmarked"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arabic::DigitSystem;
    use i18n::Lang;

    fn ar() -> Translator {
        Translator::new(Lang::Ar, DigitSystem::Latn)
    }

    #[test]
    fn the_standard_wording_comes_from_the_catalog_in_every_language() {
        let standard = MarkLabels::standard();
        for lang in [Lang::Ar, Lang::Fr, Lang::En] {
            let tr = Translator::new(lang, DigitSystem::Latn);
            for mark in Mark::ALL {
                let text = mark_label(&tr, &standard, mark);
                assert!(!text.is_empty() && text != mark.message_key(), "{lang:?} {mark:?}: `{text}`");
            }
        }
        assert_eq!(mark_label(&ar(), &standard, Mark::Absent), "غائب");
        assert_eq!(mark_label(&ar(), &standard, Mark::Excused), "غائب بعذر");
    }

    #[test]
    fn a_school_wording_replaces_the_standard_one_for_that_mark_only() {
        let labels = MarkLabels::from_pairs([("absent", "متغيّب"), ("excused", "معذور")]).unwrap();
        assert_eq!(mark_label(&ar(), &labels, Mark::Absent), "متغيّب");
        assert_eq!(mark_label(&ar(), &labels, Mark::Present), "حاضر", "the others keep the standard wording");
        let words = attendance_words(&ar(), &labels);
        assert_eq!(words.absent, "متغيّب");
        assert_eq!(words.excused, "معذور", "the school's word is used in the control too");
        assert_eq!(words.present, "حاضر");
    }

    #[test]
    fn the_control_uses_the_short_excused_word_unless_the_school_renamed_it() {
        let words = attendance_words(&ar(), &MarkLabels::standard());
        assert_eq!(words.excused, "بعذر");
        assert_eq!(words.unmarked, "لم يُسجَّل");
        assert_eq!((words.present.as_str(), words.late.as_str()), ("حاضر", "متأخر"));
    }
}
