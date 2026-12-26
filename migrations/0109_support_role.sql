-- 053 FR-006: the membership an operator acts through as "Manbitna support". Alone in its migration:
-- a new enum value cannot be used by the transaction that adds it.
ALTER TYPE role ADD VALUE IF NOT EXISTS 'support';
