import { parseSibiBookRecord, type ParsedSibiBook } from './libraryLogic';

export interface SibiDummyDataset {
  source: string;
  scrapedAt: string;
  books: ParsedSibiBook[];
}

export function parseSibiDummyDataset(payload: unknown, limit = 10): SibiDummyDataset {
  const safeLimit = Math.max(1, Math.min(50, Math.floor(limit || 10)));
  if (!payload || typeof payload !== 'object') {
    return {
      source: 'https://buku.kemendikdasmen.go.id/',
      scrapedAt: '',
      books: [],
    };
  }

  const obj = payload as {
    source?: unknown;
    scrapedAt?: unknown;
    results?: unknown;
  };

  const source =
    typeof obj.source === 'string' && obj.source.trim()
      ? obj.source.trim()
      : 'https://buku.kemendikdasmen.go.id/';
  const scrapedAt = typeof obj.scrapedAt === 'string' ? obj.scrapedAt.trim() : '';
  const rawResults = Array.isArray(obj.results) ? obj.results : [];

  const seenSlugs = new Set<string>();
  const books: ParsedSibiBook[] = [];

  for (const item of rawResults) {
    if (books.length >= safeLimit) break;
    if (!item || typeof item !== 'object') continue;
    const rec = item as Record<string, unknown>;
    if (rec.status && String(rec.status).toLowerCase() !== 'publish') continue;

    const parsed = parseSibiBookRecord(rec, source.replace(/\/+$/, ''));
    if (!parsed || !parsed.pdfUrl || seenSlugs.has(parsed.slug)) continue;
    seenSlugs.add(parsed.slug);
    books.push(parsed);
  }

  return {
    source,
    scrapedAt,
    books,
  };
}
