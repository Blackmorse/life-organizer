CREATE TABLE checklists (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    user_id BIGINT NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    name TEXT NOT NULL CHECK (btrim(name) <> ''),
    items TEXT[] NOT NULL CHECK (cardinality(items) > 0)
);
CREATE INDEX checklists_owner ON checklists(user_id, id);

CREATE TABLE reminder_checklists (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    reminder_id BIGINT NOT NULL UNIQUE REFERENCES reminder_tasks(id) ON DELETE CASCADE,
    checklist_id BIGINT REFERENCES checklists(id) ON DELETE SET NULL,
    name TEXT NOT NULL,
    items TEXT[] NOT NULL,
    checked INTEGER[] NOT NULL DEFAULT '{}'
);
CREATE INDEX reminder_checklists_source ON reminder_checklists(checklist_id);
