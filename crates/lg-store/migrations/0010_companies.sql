-- The companies that the person follows, and the jobs that each one had open when the app last read its list.
CREATE TABLE companies (
    board TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL CHECK (json_valid(value))
) STRICT;

CREATE TABLE openings (
    company TEXT NOT NULL REFERENCES companies (board) ON DELETE CASCADE,
    id TEXT NOT NULL,
    -- When the app first saw the job, in milliseconds since 1970 in UTC.
    found INTEGER NOT NULL,
    -- When a list first came without the job, while that did not prove that it is closed.
    missing INTEGER,
    value TEXT NOT NULL CHECK (json_valid(value)),
    PRIMARY KEY (company, id)
) STRICT, WITHOUT ROWID;
