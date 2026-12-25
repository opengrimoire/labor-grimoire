-- What the person decided about the CV of a job. An empty object means that the app chooses everything.
ALTER TABLE jobs ADD COLUMN plan TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(plan));
