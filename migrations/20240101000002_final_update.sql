-- Migration: Final Integrated Library Schema Update
-- Adds pg_trgm/unaccent fuzzy multi-language search, book language detection, and PDF link health check columns.

CREATE EXTENSION IF NOT EXISTS pg_trgm;
CREATE EXTENSION IF NOT EXISTS unaccent;

CREATE OR REPLACE FUNCTION f_unaccent(text)
RETURNS text AS $$
    SELECT public.unaccent('public.unaccent', $1)
$$ LANGUAGE sql IMMUTABLE PARALLEL SAFE STRICT;

ALTER TABLE books_digital
  ADD COLUMN IF NOT EXISTS language VARCHAR(10) NOT NULL DEFAULT 'id',
  ADD COLUMN IF NOT EXISTS last_checked_at TIMESTAMP NULL,
  ADD COLUMN IF NOT EXISTS is_link_valid BOOLEAN NULL;

CREATE INDEX IF NOT EXISTS idx_books_digital_language
  ON books_digital (language);

CREATE INDEX IF NOT EXISTS idx_books_digital_search_trgm
  ON books_digital USING GIN ((f_unaccent(lower(title || ' ' || author || ' ' || coalesce(synopsis, '')))) gin_trgm_ops);

CREATE INDEX IF NOT EXISTS idx_books_physical_title_trgm
  ON books_physical USING GIN (title gin_trgm_ops);

CREATE INDEX IF NOT EXISTS idx_books_physical_author_trgm
  ON books_physical USING GIN (author gin_trgm_ops);
