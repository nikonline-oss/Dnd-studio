-- ADR-0015/ADR-0070: an accepted intent leaves a durable receipt even when its batch carries no
-- events (an executable no-op, EV-1.3). Until now the receipt was derived from `event_log`, so a
-- no-op intent had nowhere to be remembered and a retry after a restart executed it again.
-- `event_log` stays the event journal; this table is the intent receipt.

CREATE TABLE intent_receipt (
    intent_id   TEXT PRIMARY KEY NOT NULL,
    intent_hash TEXT CHECK (intent_hash IS NULL OR length(intent_hash) = 64),
    last_seq    INTEGER NOT NULL CHECK (last_seq >= 0),
    at_ms       INTEGER NOT NULL
) STRICT;
-- The idempotency window is ordered by arrival time, not by sequence: a no-op shares the
-- sequence number of the event before it.
CREATE INDEX intent_receipt_at_ms ON intent_receipt (at_ms);
CREATE TRIGGER intent_receipt_no_update BEFORE UPDATE ON intent_receipt
BEGIN SELECT RAISE(ABORT, 'intent_receipt is append-only'); END;

-- Legacy campaigns: rebuild receipts from rows that already recorded an intent. `MAX` over TEXT
-- is lexicographic and ignores NULLs, so the hash and time come from the row with the highest
-- `seq` instead. Rows written before migration 0004 keep a NULL hash, which ADR-0015 already
-- treats as "same id is a repeat".
INSERT INTO intent_receipt (intent_id, intent_hash, last_seq, at_ms)
SELECT e.intent_id, e.intent_hash, e.seq, e.created_at
FROM event_log e
JOIN (
    SELECT intent_id, MAX(seq) AS last_seq
    FROM event_log
    WHERE intent_id IS NOT NULL
    GROUP BY intent_id
) m ON m.intent_id = e.intent_id AND m.last_seq = e.seq;
