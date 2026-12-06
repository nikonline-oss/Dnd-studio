-- ADR-0071/EV-2.3: a journal checkpoint is an authoritative event-sourcing base, not a network
-- view. Until now a campaign could only be rebuilt by replaying every event; there was no durable
-- base and no way to tell whether such a base belonged to the journal it came from.
--
-- `seq` is the rowid: no separate index. UPDATE is refused because a checkpoint is a statement
-- about the past; DELETE is allowed so retention can prune old bases (the file must not grow
-- without bound, and the newest checkpoint is the one a reader uses).

CREATE TABLE state_checkpoint (
    seq          INTEGER PRIMARY KEY NOT NULL CHECK (seq >= 0),
    state_format INTEGER NOT NULL CHECK (state_format >= 1),
    state_hash   TEXT NOT NULL CHECK (length(state_hash) = 64),
    prefix_hash  TEXT NOT NULL CHECK (length(prefix_hash) = 64),
    state        TEXT NOT NULL CHECK (json_valid(state)),
    created_at   INTEGER NOT NULL
) STRICT;
CREATE TRIGGER state_checkpoint_no_update BEFORE UPDATE ON state_checkpoint
BEGIN SELECT RAISE(ABORT, 'state_checkpoint is append-only; append and prune, never rewrite'); END;
