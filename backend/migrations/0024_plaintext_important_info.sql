-- Keep the original bytes until startup can convert them with the old key.
-- BYTEA preserves all UTF-8 text previously accepted, including NUL bytes.
ALTER TABLE information_entries RENAME COLUMN encrypted_value TO value;
ALTER TABLE information_entries ADD COLUMN needs_decryption BOOLEAN NOT NULL DEFAULT TRUE;
ALTER TABLE information_entries ALTER COLUMN needs_decryption SET DEFAULT FALSE;
