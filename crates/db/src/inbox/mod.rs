//! School-scoped publications and inbox reads. A refused write must leave its request uncommitted.

mod access;
pub mod attendance;
mod audience;
mod commands;
pub mod dispatch;
mod followup;
mod notices;
mod receipts;
mod revisions;
mod settings;
mod threads;

pub use access::{
    AudienceOptions, FamilyOption, OptionRow, StaffOption, children, family_options, options,
    question_children,
};
pub use audience::{Preview, preview, publish};
pub use notices::{
    Draft, Notice, NoticeList, NoticeRef, NoticeView, create_draft, get_draft, get_notice,
    list_drafts, list_notices, save_draft,
};

pub(crate) use followup::notice_reach_ctes;
pub use followup::{
    NoticeReach, RecipientStatus, Reminder, latest_notice_reach, recipient_status, remind,
};
pub use receipts::{ReceiptEvent, record_receipt};
pub use revisions::{Change, Version, change_notice, history};
pub use settings::{Settings, get_settings, set_settings, student_question_scope};
pub use threads::{
    NewThread, ThreadAction, ThreadDetail, ThreadEntry, ThreadSummary, ThreadView, change_thread,
    get_thread, list_thread_view, list_threads, review_thread, send_thread_message, start_thread,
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
