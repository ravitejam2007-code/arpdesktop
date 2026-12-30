-- Migration 0003: Persist patch description and bounded file preimage/postimage content
-- for reviewable patch application and controlled reversion across restarts.

ALTER TABLE patches ADD COLUMN description TEXT NOT NULL DEFAULT '';
ALTER TABLE patch_files ADD COLUMN preimage_content TEXT;
ALTER TABLE patch_files ADD COLUMN postimage_content TEXT;
