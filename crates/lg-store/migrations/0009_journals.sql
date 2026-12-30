-- The notes of the person about an application, and the people of the company.
ALTER TABLE applications ADD COLUMN journal TEXT CHECK (json_valid(journal));
