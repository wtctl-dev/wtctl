-- Only for people to see. Folders are moved, copied and deleted without the
-- server knowing, so nothing may rely on it.
ALTER TABLE environment ADD COLUMN last_known_path TEXT;
-- When a command in the worktree last used the environment, in seconds since
-- 1970.
ALTER TABLE environment ADD COLUMN last_used INTEGER;
