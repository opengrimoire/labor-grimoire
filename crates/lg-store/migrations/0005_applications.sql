-- How far the application to each job is. The list of jobs reads it, and a column after the long text of a posting would
-- be slow to reach, so it has its own table. Each job has one row.
CREATE TABLE applications (
    job TEXT PRIMARY KEY NOT NULL REFERENCES jobs (id) ON DELETE CASCADE,
    life TEXT NOT NULL CHECK (json_valid(life)),
    -- The files that the app made for this job, or nothing before the first ones.
    files TEXT CHECK (json_valid(files))
) STRICT;

INSERT INTO applications (job, life) SELECT id, '{"stage":{"stage":"saved"}}' FROM jobs;

-- An exact copy of what the person sent. It is written once and never changes. The life of a job names its copy.
CREATE TABLE copies (
    id TEXT PRIMARY KEY NOT NULL,
    content TEXT NOT NULL CHECK (json_valid(content))
) STRICT;

CREATE TABLE copy_files (
    copy TEXT NOT NULL REFERENCES copies (id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    bytes BLOB NOT NULL,
    PRIMARY KEY (copy, name)
) STRICT;
