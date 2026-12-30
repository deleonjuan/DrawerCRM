-- View-level settings (row height, frozen columns…) as JSON; NULL = the defaults.
ALTER TABLE view ADD COLUMN options TEXT;
