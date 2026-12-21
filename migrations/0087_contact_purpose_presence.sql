-- 038: a call made about a presence request is a 004 contact attempt with its own purpose (FR-024,
-- research R9). The new value is not used in this transaction; 0087 links the attempt to the request.
ALTER TYPE contact_purpose ADD VALUE 'presence_request';
