//! 054 US2: the one list behind «الرسائل» (conversations and the older private threads) and its search.

use chrono::{DateTime, Utc};
use domain::Role;
use domain::conversations::ConversationKind;
use uuid::Uuid;

use crate::context::Request;
use crate::conversations::rooms::ConversationSummary;
use crate::conversations::{Refusal, direct, rooms, search};
use crate::inbox::{self, ThreadSummary, ThreadView};

const PAGE: usize = 50;
/// shortcut: a search matches thread names, subjects and children among this many of the newest threads; a school with more
/// needs the match in SQL.
const SEARCHED_THREADS: i64 = 200;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    #[default]
    All,
    Private,
    Groups,
    Discussions,
}

impl Kind {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "all" => Some(Self::All),
            "private" => Some(Self::Private),
            "groups" => Some(Self::Groups),
            "discussions" => Some(Self::Discussions),
            _ => None,
        }
    }

    fn takes(self, kind: ConversationKind) -> bool {
        match self {
            Self::All => true,
            Self::Private => kind == ConversationKind::Direct,
            Self::Groups => kind == ConversationKind::GroupRoom,
            Self::Discussions => kind == ConversationKind::NoticeDiscussion,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Only {
    Unread,
    Enquiries,
    Handover,
}

impl Only {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "unread" => Some(Self::Unread),
            "enquiries" => Some(Self::Enquiries),
            "handover" => Some(Self::Handover),
            _ => None,
        }
    }
}

pub enum Item {
    Conversation(Box<ConversationSummary>),
    Thread(ThreadSummary),
}

impl Item {
    pub fn updated_at(&self) -> DateTime<Utc> {
        match self {
            Self::Conversation(c) => c.updated_at,
            Self::Thread(t) => t.updated_at,
        }
    }

    fn id(&self) -> Uuid {
        match self {
            Self::Conversation(c) => c.id,
            Self::Thread(t) => t.id,
        }
    }
}

pub struct Page {
    pub items: Vec<Item>,
    /// Ask for what is older than this to read on.
    pub next_before: Option<DateTime<Utc>>,
    /// Whether the person has any office enquiry or thread to take over, so the filter is offered.
    pub enquiries: bool,
    pub handover: bool,
}

pub struct Found {
    pub conversations: Vec<Item>,
    /// People the person may write to who have no conversation with them yet.
    pub people: Vec<direct::Recipient>,
    pub posts: Vec<search::SearchHit>,
}

pub(crate) fn refused(error: inbox::Refusal) -> Refusal {
    match error {
        inbox::Refusal::Forbidden => Refusal::Forbidden,
        inbox::Refusal::Missing => Refusal::Missing,
        inbox::Refusal::Db(error) => Refusal::Db(error),
        _ => Refusal::Invalid,
    }
}

/// Students have no conversations; their older threads stay listed.
async fn conversations(req: &Request<'_>) -> Result<Vec<ConversationSummary>, Refusal> {
    if req.actor.role == Role::Student {
        return Ok(Vec::new());
    }
    rooms::list_rows(req).await
}

pub async fn list(
    req: &Request<'_>,
    kind: Kind,
    only: Option<Only>,
    before: Option<DateTime<Utc>>,
) -> Result<Page, Refusal> {
    let mut items = Vec::new();
    if matches!(only, None | Some(Only::Unread)) {
        // shortcut: the conversation query keeps its newest 100; older ones are reached by search.
        items.extend(
            conversations(req)
                .await?
                .into_iter()
                .filter(|c| kind.takes(c.kind))
                .filter(|c| only.is_none() || c.unread_count > 0)
                .filter(|c| before.is_none_or(|b| c.updated_at < b))
                .map(|c| Item::Conversation(Box::new(c))),
        );
    }
    if matches!(kind, Kind::All | Kind::Private) {
        let view = match only {
            Some(Only::Enquiries) => ThreadView::Office,
            Some(Only::Handover) => ThreadView::Handover,
            _ => ThreadView::Mine,
        };
        let threads = inbox::recent_threads(req, view, only == Some(Only::Unread), before, PAGE as i64 + 1).await.map_err(refused)?;
        items.extend(threads.into_iter().map(Item::Thread));
    }
    items.sort_by(|a, b| (b.updated_at(), b.id()).cmp(&(a.updated_at(), a.id())));
    let more = items.len() > PAGE;
    items.truncate(PAGE);
    // shortcut: two rows with the very same instant on a page boundary lose the second one.
    let next_before = items.last().filter(|_| more).map(Item::updated_at);
    let office = req.actor.role.is_office();
    let has = async |view| -> Result<bool, Refusal> {
        Ok(office && !inbox::recent_threads(req, view, false, None, 1).await.map_err(refused)?.is_empty())
    };
    Ok(Page {
        items,
        next_before,
        enquiries: has(ThreadView::Office).await?,
        handover: has(ThreadView::Handover).await?,
    })
}

pub async fn search(req: &Request<'_>, query: &str, guardian_label: &str) -> Result<Found, Refusal> {
    let needle = arabic::normalise(query.trim());
    if needle.is_empty() {
        return Ok(Found { conversations: Vec::new(), people: Vec::new(), posts: Vec::new() });
    }
    let matches = |text: &str| arabic::normalise(text).contains(&needle);
    let all = conversations(req).await?;
    let known: Vec<Uuid> = all.iter().filter_map(|c| c.peer.as_ref().map(|p| p.person_id)).collect();
    let mut found: Vec<Item> = all
        .into_iter()
        .filter(|c| matches(&c.name))
        .map(|c| Item::Conversation(Box::new(c)))
        .collect();
    let threads = inbox::recent_threads(req, ThreadView::Mine, false, None, SEARCHED_THREADS).await.map_err(refused)?;
    found.extend(
        threads
            .into_iter()
            .filter(|t| [&t.counterpart, &t.title, &t.subject, &t.child].into_iter().flatten().any(|text| matches(text)))
            .map(Item::Thread),
    );
    found.sort_by_key(|i| std::cmp::Reverse(i.updated_at()));
    let mut people = direct::recipients(req, query, 20).await?;
    people.retain(|p| !known.contains(&p.person_id));
    let posts = match req.actor.role {
        Role::Student => Vec::new(),
        _ => search::search(req, query, 20, guardian_label).await?,
    };
    Ok(Found { conversations: found, people, posts })
}
