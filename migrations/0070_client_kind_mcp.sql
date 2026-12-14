-- 026: personal access tokens for the Manbitna MCP server (FR-002).
-- The new enum value is not referenced in this transaction; 0071 adds the column and functions.
ALTER TYPE client_kind ADD VALUE 'mcp';
