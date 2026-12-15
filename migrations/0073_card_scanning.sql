-- 027: entrance card scanning (FR-014, FR-015, FR-020). Every new enum value is added here: a value is
-- usable only after its transaction commits, so 0073 can rely on them.

-- A school-scoped grant for staff who scan at the entrance but do not teach the register (for example
-- reception). Created, expired and revoked like any other grant (001).
ALTER TYPE permission ADD VALUE 'card_scanning';

-- The outcomes an entrance scan adds (research R7).
ALTER TYPE check_in_outcome ADD VALUE 'no_session';
ALTER TYPE check_in_outcome ADD VALUE 'choose';
ALTER TYPE check_in_outcome ADD VALUE 'stale_choice';
ALTER TYPE check_in_outcome ADD VALUE 'not_authorised';
