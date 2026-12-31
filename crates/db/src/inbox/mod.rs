//! School-scoped publications and inbox reads. A refused write must leave its request uncommitted.

mod access;
pub mod attendance;
mod audience;
mod child_items;
pub(crate) mod commands;
pub mod dispatch;
pub mod facts;
pub mod lesson_alert;
// Foundation 038–040 (2026-12-20): staff alerts
pub mod staff_dispatch;
mod followup;
mod notices;
mod receipts;
mod revisions;
mod settings;
mod threads;
pub(crate) use threads::{recent_threads, unread_threads};

pub use access::{
    AudienceOptions, FamilyOption, OptionRow, StaffOption, children, family_options, options, pupil_options,
    question_children,
};
pub use audience::{GuardianChoice, Preview, PupilPreview, choose_guardian, preview, publish, publish_confirmed};
pub use child_items::{ChildItemRow, child_item_ref, child_items, close_child_item, close_child_items};
pub use notices::{
    Draft, Notice, NoticeList, NoticeRef, NoticeView, create_draft, get_draft, get_notice,
    list_drafts, list_notices, save_draft,
};

pub use followup::{NoticeReach, RecipientStatus, Reminder, latest_notice_reach, recipient_status, remind, remind_items};
pub(crate) use followup::notice_reach_ctes;
pub use receipts::{ReceiptEvent, record_receipt};
pub use revisions::{Change, Version, change_notice, history};
pub use settings::{Settings, ages_fit, get_settings, set_settings, student_question_scope};
pub use threads::{
    NewThread, ThreadAction, ThreadDetail, ThreadEntry, ThreadSummary, ThreadView, assigned_to, change_thread,
    get_thread, list_thread_view, list_threads, reply_threads, review_thread, send_thread_message, start_thread,
};

#[derive(Debug)]
pub enum Refusal {
    Missing,
    Forbidden,
    Invalid,
    GroupUnavailable,
    Revision,
    AudienceChanged,
    KeyReused,
    AcknowledgementUnavailable,
    /// FR-030: a selected pupil reaches no guardian and the sender did not confirm.
    PupilsUnconfirmed,
    /// FR-037: the audience resolves to nobody.
    NoRecipients,
    Db(crate::Error),
}

impl From<crate::Error> for Refusal {
    fn from(error: crate::Error) -> Self {
        Self::Db(error)
    }
}

impl From<tokio_postgres::Error> for Refusal {
    fn from(error: tokio_postgres::Error) -> Self {
        Self::Db(error.into())
    }
}
