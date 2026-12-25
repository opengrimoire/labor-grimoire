-- The profile of the person with its open reviews, as one JSON document in one row. A save is one statement, and no
-- other table points to a fact inside it.
CREATE TABLE dossier (
    id INTEGER PRIMARY KEY NOT NULL CHECK (id = 1),
    value TEXT NOT NULL CHECK (json_valid(value))
) STRICT;
