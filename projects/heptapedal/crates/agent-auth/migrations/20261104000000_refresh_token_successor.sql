-- The token a refresh issued in exchange for this one (its SHA-256, like
-- token_hash). Lets a retry shortly after a refresh whose response was lost
-- be told apart from reuse: if the successor was never used, the client never
-- got it, so the retry is answered instead of revoking the grant (see
-- grants::REUSE_GRACE_SECONDS). NULL for a token not yet used, for one used
-- before this column existed, and for a successor abandoned by such a retry.
ALTER TABLE refresh_tokens ADD COLUMN replaced_by BYTEA;
