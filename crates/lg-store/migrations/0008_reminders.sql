-- When the app reminds the person of the application. Without a value, some days after the sending.
ALTER TABLE applications ADD COLUMN reminder TEXT CHECK (json_valid(reminder));
