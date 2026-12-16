import fs from 'node:fs';
import path from 'node:path';
import test from 'node:test';
import assert from 'node:assert/strict';
import { parseSibiDummyDataset } from './sibiDummyScrape';

test('shared/kemendikdasmen_dummy_scrape.json parses into valid SIBI books', () => {
  const fixturePath = path.resolve(process.cwd(), 'shared/kemendikdasmen_dummy_scrape.json');
  const raw = fs.readFileSync(fixturePath, 'utf8');
  const parsedJson = JSON.parse(raw) as unknown;

  const dataset = parseSibiDummyDataset(parsedJson, 12);
  assert.equal(dataset.source, 'https://buku.kemendikdasmen.go.id/');
  assert.equal(dataset.books.length, 10);

  for (const book of dataset.books) {
    assert.ok(book.title.length > 0, 'title must be non-empty');
    assert.ok(book.slug.length > 0, 'slug must be non-empty');
    assert.ok(
      book.sourceUrl.startsWith('https://buku.kemendikdasmen.go.id/katalog/'),
      `unexpected sourceUrl: ${book.sourceUrl}`,
    );
    assert.ok(book.pdfUrl && /\.pdf(\?|$)/i.test(book.pdfUrl), `invalid pdfUrl: ${book.pdfUrl}`);
    assert.ok(book.coverUrl && book.coverUrl.startsWith('https://'), 'coverUrl must be https');
    assert.ok(book.author.length > 0, 'author must be non-empty');
    assert.ok(book.isbn && book.isbn.length >= 10, 'isbn must be populated');
    assert.ok(Array.isArray(book.pages) && book.pages.length >= 2, 'pages must be populated');
  }
});

test('parseSibiDummyDataset respects limit and skips unpublished/invalid records', () => {
  const dataset = parseSibiDummyDataset(
    {
      source: 'https://buku.kemendikdasmen.go.id/',
      results: [
        {
          title: 'Draft Buku',
          slug: 'draft-buku',
          attachment: 'https://static-sc.cloudapp.web.id/draft.pdf',
          status: 'draft',
        },
        {
          title: 'Buku Tanpa PDF',
          slug: 'tanpa-pdf',
          attachment: '',
          status: 'publish',
        },
        {
          title: 'Buku Valid 1',
          slug: 'buku-valid-1',
          attachment: 'https://static-sc.cloudapp.web.id/valid-1.pdf',
          image: 'https://static-sc.cloudapp.web.id/valid-1.png',
          writer: 'Tim Penulis',
          status: 'publish',
        },
        {
          title: 'Buku Valid 2',
          slug: 'buku-valid-2',
          attachment: 'https://static-sc.cloudapp.web.id/valid-2.pdf',
          image: 'https://static-sc.cloudapp.web.id/valid-2.png',
          writer: 'Tim Penulis',
          status: 'publish',
        },
      ],
    },
    1,
  );

  assert.equal(dataset.books.length, 1);
  assert.equal(dataset.books[0].slug, 'buku-valid-1');
});
