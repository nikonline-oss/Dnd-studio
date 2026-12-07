-- ADR-0075/EV-1.3a: rows an executable plugin staged through `ctx.store`, committed as events.
-- The namespace is the package content hash, matching the helper's own overlay (ADR-0066): a new
-- content starts empty and an uninstall never deletes what the old content wrote.

CREATE TABLE plugin_store (
    plugin_sha256 TEXT NOT NULL CHECK (length(plugin_sha256) = 64),
    key           TEXT NOT NULL,
    value         TEXT NOT NULL CHECK (json_valid(value)),
    updated_at    INTEGER NOT NULL,
    PRIMARY KEY (plugin_sha256, key)
) STRICT, WITHOUT ROWID;

-- State format 2 includes plugin_store. These derived bases were encoded as format 1;
-- never relabel their hashes. The existing opener backs up the whole database before migration.
DELETE FROM state_checkpoint;
