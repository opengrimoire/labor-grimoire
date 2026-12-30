-- The saved jobs. The fields, the requirements and the text of the posting are apart, and the text is last, so the list
-- of jobs reads only the first columns. The text never changes, because each requirement is a place in it.
CREATE TABLE jobs (
    id TEXT PRIMARY KEY NOT NULL,
    -- Milliseconds since 1970 in UTC.
    added INTEGER NOT NULL,
    -- The first words of the text, for a list that has no title for the job.
    opening TEXT NOT NULL,
    about TEXT NOT NULL CHECK (json_valid(about)),
    requirements TEXT NOT NULL CHECK (json_valid(requirements)),
    posting TEXT NOT NULL
) STRICT;
