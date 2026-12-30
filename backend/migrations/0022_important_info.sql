CREATE TABLE information_folders (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    user_id BIGINT NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    parent_id BIGINT,
    name TEXT NOT NULL CHECK (char_length(name) BETWEEN 1 AND 200),
    UNIQUE (user_id, id),
    FOREIGN KEY (user_id, parent_id) REFERENCES information_folders(user_id, id) ON DELETE RESTRICT
);

CREATE INDEX information_folders_parent_idx ON information_folders(user_id, parent_id);

CREATE TABLE information_entries (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    user_id BIGINT NOT NULL,
    folder_id BIGINT NOT NULL,
    title TEXT NOT NULL CHECK (char_length(title) BETWEEN 1 AND 200),
    encrypted_value BYTEA NOT NULL,
    FOREIGN KEY (user_id, folder_id) REFERENCES information_folders(user_id, id) ON DELETE RESTRICT
);

CREATE INDEX information_entries_folder_idx ON information_entries(user_id, folder_id);
