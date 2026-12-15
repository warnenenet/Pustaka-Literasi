-- Scraper Metadata Migration: adds scraped_at timestamp and URL lookup indexes for crawler deduplication

ALTER TABLE books_digital
  ADD COLUMN IF NOT EXISTS scraped_at TIMESTAMPTZ NULL;

CREATE INDEX IF NOT EXISTS idx_books_digital_pdf_url
  ON books_digital (pdf_url);

CREATE INDEX IF NOT EXISTS idx_books_digital_source_url
  ON books_digital (source_url);
