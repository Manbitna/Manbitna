-- 017: sessions of the iPhone app are labelled as such in the account's session list (015 FR-016).
-- The new value is not used in this transaction; no function or CHECK enumerates client kinds.
ALTER TYPE client_kind ADD VALUE 'ios';
