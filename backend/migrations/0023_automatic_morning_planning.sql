-- Requeue only unanswered legacy prompts. Leave past decisions and
-- informational messages alone.
UPDATE morning_offers
SET state = 'pending', next_attempt_at = statement_timestamp()
WHERE state = 'sent' AND NOT backlog_ready AND valid_until > statement_timestamp();

ALTER TABLE morning_offers DROP CONSTRAINT morning_offers_state_check;
ALTER TABLE morning_offers ADD CHECK (
    state IN ('pending', 'ready', 'sent', 'accepted', 'declined', 'expired')
);

DROP INDEX morning_offers_due;
CREATE INDEX morning_offers_due ON morning_offers(next_attempt_at, due_at)
WHERE state IN ('pending', 'ready');
