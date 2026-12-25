-- The letter of the application as the person left it. Without one, nobody began it.
ALTER TABLE applications ADD COLUMN letter TEXT CHECK (json_valid(letter));
