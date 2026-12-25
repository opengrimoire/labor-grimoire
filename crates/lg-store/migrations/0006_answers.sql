-- The answers that the person gave to forms, as one JSON document in one row, like the profile. They are few, and the
-- app needs all of them for each form.
CREATE TABLE library (
    id INTEGER PRIMARY KEY NOT NULL CHECK (id = 1),
    value TEXT NOT NULL CHECK (json_valid(value))
) STRICT;

-- The form of the application: its questions, and what the person said there. Without one it has the usual questions.
ALTER TABLE applications ADD COLUMN form TEXT CHECK (json_valid(form));
