-- Group by (up to 3 fields), saved with the view like sort: JSON of Vec<GroupItem>, NULL = none.
ALTER TABLE view ADD COLUMN "group" TEXT;
