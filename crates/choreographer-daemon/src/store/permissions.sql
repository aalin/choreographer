
    -- What the user has decided about the permissions that `choreographer.toml` asks for. A row is
    -- deleted when the file no longer asks. Without a confirmation, the user has only seen it.
    CREATE TABLE permissions (
        project_id INTEGER NOT NULL REFERENCES projects (id),
        permission TEXT NOT NULL,
        is_confirmed INTEGER NOT NULL,
        PRIMARY KEY (project_id, permission)
    ) STRICT;
