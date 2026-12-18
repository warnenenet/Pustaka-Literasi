import test from 'node:test';
import assert from 'node:assert/strict';
import {
  STYLE_PROMPTS,
  annotateTtsExpressionTags,
  buildGeminiTtsPayload,
  classifyKemendikdasmenUrl,
  computeBookStackLayers,
  computeCornerPeelGeometry,
  computeFluidReaderLayout,
  computeLevenshteinDistance,
  computePageTurnArc,
  computeTrigramSimilarity,
  detectLanguageFromText,
  detectTtsSectionStyle,
  discoverCatalogLinksFromHtml,
  easeInOutCubic,
  evaluateReadingFluency,
  extractMetadataFromHtml,
  filterAndSortDigitalBooks,
  getFlipbookSpread,
  getMagazineBookSpread,
  isLoanOverdue,
  isSafePublicHttpUrlSyntax,
  isTouchOrTabletEnvironment,
  parseAppRoute,
  parseRobotsTxtAndCheckAllowed,
  parseSibiBookRecord,
  pickRandomBookId,
  searchPhysicalBooksFuzzy,
  splitTextForNaturalSpeech,
  validateDoublePasswordInput,
  type DigitalBook,
  type PhysicalBook,
} from './libraryLogic';

const sampleBooks: DigitalBook[] = [
  {
    id: '1',
    title: 'Arsitektur Kompilator Modern',
    author: 'Dr. Evan Chen',
    genre: 'Teknologi',
    isbn: '978-602-001',
    synopsis: 'Pembahasan sistem dan kompilator.',
    coverUrl: null,
    accentColor: '#1E3A5F',
    rating: 4.9,
    publishedYear: 2025,
    totalPages: 2,
    language: 'id',
    pages: ['Halaman 1', 'Halaman 2'],
  },
  {
    id: '2',
    title: 'Bumi & Langit Nusantara',
    author: 'Raka Pratama',
    genre: 'Sejarah',
    isbn: '978-602-002',
    synopsis: 'Sejarah jalur rempah.',
    coverUrl: null,
    accentColor: '#7C4A21',
    rating: 4.8,
    publishedYear: 2024,
    totalPages: 2,
    language: 'id',
    pages: ['Halaman 1', 'Halaman 2'],
  },
  {
    id: '3',
    title: 'Distributed Systems & WebAssembly Architecture',
    author: 'Dr. Clara Vance',
    genre: 'Teknologi',
    isbn: '978-1-4920-9101-1',
    synopsis: 'A practical guide to systems and architecture.',
    coverUrl: null,
    accentColor: '#0F172A',
    rating: 4.7,
    publishedYear: 2026,
    totalPages: 2,
    language: 'en',
    pages: ['Chapter 1', 'Chapter 2'],
  },
];

test('isLoanOverdue checks overdue state cleanly without fines', () => {
  assert.equal(isLoanOverdue('2026-12-10', '2026-12-09', null), false);
  assert.equal(isLoanOverdue('2026-12-05', '2026-12-09', null), true);
  assert.equal(isLoanOverdue('2026-12-05', '2026-12-09', '2026-12-06'), false);
});

test('getFlipbookSpread calculates 2-page spread bounds and curved page-turn arc', () => {
  assert.deepEqual(getFlipbookSpread(4, 0), {
    leftPageIndex: 0,
    rightPageIndex: 1,
    totalSpreads: 2,
  });
  assert.deepEqual(getFlipbookSpread(3, 1), {
    leftPageIndex: 2,
    rightPageIndex: 1 > 2 ? 3 : null,
    totalSpreads: 2,
  });
  assert.equal(easeInOutCubic(0), 0);
  assert.equal(easeInOutCubic(0.5), 0.5);
  assert.equal(easeInOutCubic(1), 1);

  const midTurn = computePageTurnArc(0.5, 400);
  assert.equal(midTurn.liftY > 25, true);
  assert.equal(midTurn.curlArch > 17, true);
  assert.deepEqual(computeBookStackLayers(0, 3), { leftLayers: 2, rightLayers: 6 });
  assert.deepEqual(computeBookStackLayers(2, 3), { leftLayers: 6, rightLayers: 2 });

  const coverSpread = getMagazineBookSpread(4, 0);
  assert.equal(coverSpread.isCover, true);
  assert.equal(coverSpread.displayLabel, '1 / 5');
  const firstOpen = getMagazineBookSpread(4, 1);
  assert.equal(firstOpen.isCover, false);
  assert.equal(firstOpen.displayLabel, '2 - 3 / 5');
  assert.equal(firstOpen.leftPageIndex, 0);
  assert.equal(firstOpen.rightPageIndex, 1);
});

test('filterAndSortDigitalBooks filters by genre, language, letter, and typo/synonym search', () => {
  const tech = filterAndSortDigitalBooks(sampleBooks, { genre: 'Teknologi' });
  assert.equal(tech.total, 2);

  const englishOnly = filterAndSortDigitalBooks(sampleBooks, { language: 'en' });
  assert.equal(englishOnly.total, 1);
  assert.equal(englishOnly.items[0].id, '3');

  const letterB = filterAndSortDigitalBooks(sampleBooks, { letter: 'B' });
  assert.equal(letterB.total, 1);
  assert.equal(letterB.items[0].title, 'Bumi & Langit Nusantara');

  const typoMatch = filterAndSortDigitalBooks(sampleBooks, { query: 'arsitekture' });
  assert.equal(typoMatch.items.some((b) => b.id === '1'), true);

  const synonymMatch = filterAndSortDigitalBooks(sampleBooks, { query: 'history' });
  assert.equal(synonymMatch.items.some((b) => b.id === '2'), true);

  const sortedZa = filterAndSortDigitalBooks(sampleBooks, { sort: 'za', perPage: 2, page: 1 });
  assert.equal(sortedZa.items.length, 2);
  assert.equal(sortedZa.items[0].title, 'Distributed Systems & WebAssembly Architecture');
  assert.equal(sortedZa.totalPages, 2);
});

test('extractMetadataFromHtml extracts meta tags and language cleanly', () => {
  const html = `
    <html lang="en-US">
      <head>
        <title>Fallback Title</title>
        <meta property="og:title" content="Introduction to Rust WebAssembly" />
        <meta name="author" content="Sari Wulandari" />
        <meta name="keywords" content="Teknologi, Rust, WASM" />
        <meta name="description" content="A concise guide to systems programming and browser canvases." />
      </head>
    </html>
  `;
  const meta = extractMetadataFromHtml(html, 'https://example.org/rust-wasm');
  assert.equal(meta.title, 'Introduction to Rust WebAssembly');
  assert.equal(meta.author, 'Sari Wulandari');
  assert.equal(meta.genre, 'Teknologi');
  assert.equal(meta.language, 'en');
});

test('detectLanguageFromText and searchPhysicalBooksFuzzy support bilingual TTS & autocomplete', () => {
  assert.equal(
    detectLanguageFromText('This is a modern guide for distributed systems and engineering.'),
    'en',
  );
  assert.equal(
    detectLanguageFromText('Buku panduan untuk siswa dan guru tentang teknik konstruksi kapal.'),
    'id',
  );
  assert.equal(computeTrigramSimilarity('sejarah', 'sejrah') > 0.35, true);

  const phyCatalog: PhysicalBook[] = [
    {
      id: 'p1',
      title: 'Buku Sejarah Kelas 10',
      author: 'Kemendikdasmen',
      genre: 'Sejarah',
      isbn: '978-602-111',
      shelfCode: 'AUTO-IDX',
      totalCopies: 3,
      availableCopies: 2,
    },
    {
      id: 'p2',
      title: 'Prinsip Optika & Interferensi',
      author: 'Eliza C. Vance',
      genre: 'Sains',
      isbn: '978-602-222',
      shelfCode: 'RAK-SAI-C1',
      totalCopies: 5,
      availableCopies: 4,
    },
  ];

  const hits = searchPhysicalBooksFuzzy(phyCatalog, 'sejrah');
  assert.equal(hits.length >= 1, true);
  assert.equal(hits[0].id, 'p1');
});

test('computeCornerPeelGeometry produces physically bound diagonal fold polygons', () => {
  const nextEarly = computeCornerPeelGeometry(400, 560, 0.35, 'next', 'bottom');
  assert.equal(nextEarly.peeledPoly.length >= 3, true);
  assert.equal(nextEarly.frontPoly.length >= 3, true);
  assert.equal(nextEarly.backPoly.length, nextEarly.peeledPoly.length);
  assert.equal(nextEarly.peelPoint.y < 560, true);
  assert.equal(nextEarly.peelPoint.x < 400, true);
  assert.equal(Math.hypot(nextEarly.peelPoint.x, nextEarly.peelPoint.y - 560) <= 400, true);

  const prevMid = computeCornerPeelGeometry(400, 560, 0.5, 'prev', 'bottom');
  assert.equal(prevMid.peeledPoly.length >= 3, true);
  assert.equal(prevMid.backPoly.length, prevMid.peeledPoly.length);
  assert.equal(Math.hypot(prevMid.peelPoint.x, prevMid.peelPoint.y - 560) <= 400, true);
});

test('SSRF validator blocks local/private URLs and allows public HTTPS URLs', () => {
  assert.equal(isSafePublicHttpUrlSyntax('https://buku.kemendikdasmen.go.id/katalog/'), true);
  assert.equal(isSafePublicHttpUrlSyntax('http://127.0.0.1:3000/api'), false);
  assert.equal(isSafePublicHttpUrlSyntax('http://localhost/admin'), false);
  assert.equal(isSafePublicHttpUrlSyntax('http://169.254.169.254/latest/meta-data'), false);
  assert.equal(isSafePublicHttpUrlSyntax('http://10.0.0.5/secret'), false);
  assert.equal(isSafePublicHttpUrlSyntax('http://192.168.1.1/router'), false);
  assert.equal(isSafePublicHttpUrlSyntax('file:///etc/passwd'), false);
});

test('classifyKemendikdasmenUrl and parseSibiBookRecord handle single books and catalog URLs', () => {
  const single = classifyKemendikdasmenUrl(
    'https://buku.kemendikdasmen.go.id/katalog/buku-panduan-guru-dasar-dasar-teknik-konstruksi-kapal-untuk-smkmak-kelas-x',
  );
  assert.equal(single.isSibi, true);
  assert.equal(single.mode, 'single');
  assert.equal(
    single.slug,
    'buku-panduan-guru-dasar-dasar-teknik-konstruksi-kapal-untuk-smkmak-kelas-x',
  );

  const catalog = classifyKemendikdasmenUrl('https://buku.kemendikdasmen.go.id/katalog/');
  assert.equal(catalog.isSibi, true);
  assert.equal(catalog.mode, 'catalog');

  const parsed = parseSibiBookRecord({
    title: 'Buku Panduan Guru Dasar-Dasar Teknik Konstruksi Kapal untuk SMK/MAK Kelas X',
    slug: 'buku-panduan-guru-dasar-dasar-teknik-konstruksi-kapal-untuk-smkmak-kelas-x',
    writer: 'Lilik Mutiatul Khoiron, Danang Kurniawan',
    publisher: 'Pusat Perbukuan',
    isbn: '978-623-194-536-5',
    image: 'https://static-sc.cloudapp.web.id/content/image/cover.png',
    attachment: 'https://static-sc.cloudapp.web.id/content/pdf/book.pdf',
    subject: 'dasar_dasar_teknik_konstruksi_kapal',
    level: 'SMA/MA/SMK/MAK',
    class: '10',
    curriculum: '2023',
    chapters: [{ chapter_number: '1-Jan', chapter_title: 'Perencanaan Manufaktur Kapal' }],
  });

  assert.ok(parsed);
  assert.equal(parsed.author, 'Lilik Mutiatul Khoiron, Danang Kurniawan');
  assert.equal(parsed.isbn, '978-623-194-536-5');
  assert.equal(parsed.pdfUrl, 'https://static-sc.cloudapp.web.id/content/pdf/book.pdf');
  assert.equal(parsed.coverUrl, 'https://static-sc.cloudapp.web.id/content/image/cover.png');
  assert.equal(parsed.genre, 'Teknologi');
  assert.equal(parsed.pages?.length, 2);
});

test('discoverCatalogLinksFromHtml and extractMetadataFromHtml extract PDF links and JSON-LD', () => {
  const html = `
    <html>
      <head>
        <title>Katalog Pustaka</title>
        <script type="application/ld+json">
          {
            "@type": "Book",
            "name": "Rekayasa Perangkat Lunak",
            "author": { "name": "Budi Santoso" },
            "isbn": "978-602-555-1",
            "encoding": { "contentUrl": "/files/rpl-2026.pdf" }
          }
        </script>
      </head>
      <body>
        <a href="/katalog/buku-1">Buku 1</a>
        <a href="/katalog/buku-2">Buku 2</a>
        <a href="/files/panduan.pdf">Unduh Panduan PDF</a>
      </body>
    </html>
  `;
  const meta = extractMetadataFromHtml(html, 'https://pustaka.example.org/katalog/rpl');
  assert.equal(meta.title, 'Rekayasa Perangkat Lunak');
  assert.equal(meta.author, 'Budi Santoso');
  assert.equal(meta.isbn, '978-602-555-1');
  assert.equal(meta.pdfUrl, 'https://pustaka.example.org/files/rpl-2026.pdf');

  const links = discoverCatalogLinksFromHtml(html, 'https://pustaka.example.org/katalog/');
  assert.equal(links.detailPageUrls.length, 2);
  assert.equal(links.pdfUrls.length, 1);
  assert.equal(links.pdfUrls[0], 'https://pustaka.example.org/files/panduan.pdf');
});

test('isTouchOrTabletEnvironment detects Android, tablet, and coarse pointer devices accurately', () => {
  assert.equal(
    isTouchOrTabletEnvironment({ maxTouchPoints: 0, coarsePointer: false, userAgent: 'Mozilla/5.0 X11', innerWidth: 1440 }),
    false,
  );
  assert.equal(
    isTouchOrTabletEnvironment({ maxTouchPoints: 5, coarsePointer: true, userAgent: 'Mozilla/5.0 Android 14', innerWidth: 412 }),
    true,
  );
  assert.equal(
    isTouchOrTabletEnvironment({ maxTouchPoints: 0, coarsePointer: false, userAgent: 'Mozilla/5.0 (iPad; CPU OS 17_0)', innerWidth: 1024 }),
    true,
  );
  assert.equal(
    isTouchOrTabletEnvironment({ maxTouchPoints: 0, coarsePointer: false, userAgent: 'Mozilla/5.0 Desktop', innerWidth: 768 }),
    true,
  );
});

test('pickRandomBookId selects random books without repeating immediately', () => {
  assert.equal(pickRandomBookId([]), null);
  assert.equal(pickRandomBookId([{ id: 'only' }], 'only'), 'only');

  const list = [{ id: 'a' }, { id: 'b' }, { id: 'c' }];
  const picked = pickRandomBookId(list, 'b', () => 0.1);
  assert.equal(picked, 'a');
  const picked2 = pickRandomBookId(list, 'b', () => 0.9);
  assert.equal(picked2, 'c');
  assert.notEqual(pickRandomBookId(list, 'a', () => 0), 'a');
});

test('parseAppRoute resolves unified reader standalone (/read/:id), /loans, and embed (/embed/:id) routes', () => {
  assert.deepEqual(parseAppRoute('/'), { kind: 'home' });
  assert.deepEqual(parseAppRoute('/loans'), { kind: 'loans' });
  assert.deepEqual(parseAppRoute('/admin'), { kind: 'admin' });
  assert.deepEqual(parseAppRoute('/librarian'), { kind: 'librarian' });
  assert.deepEqual(parseAppRoute('/login'), { kind: 'login' });
  assert.deepEqual(parseAppRoute('/read/bk-001'), {
    kind: 'read',
    bookId: 'bk-001',
    isEmbed: false,
  });
  assert.deepEqual(parseAppRoute('/embed/bk-001'), {
    kind: 'embed',
    bookId: 'bk-001',
    isEmbed: true,
  });
  assert.deepEqual(parseAppRoute('/embed/book/bk-002'), {
    kind: 'embed',
    bookId: 'bk-002',
    isEmbed: true,
  });
});

test('filterAndSortDigitalBooks renders full 40-book catalog cleanly when perPage is 50', () => {
  const catalog40: DigitalBook[] = Array.from({ length: 40 }, (_, idx) => ({
    ...sampleBooks[idx % sampleBooks.length],
    id: `bk-${idx + 1}`,
    title: `Buku Koleksi ${String(idx + 1).padStart(2, '0')}`,
  }));
  const result = filterAndSortDigitalBooks(catalog40, { perPage: 50, page: 1 });
  assert.equal(result.total, 40);
  assert.equal(result.items.length, 40);
  assert.equal(result.totalPages, 1);
});

test('computeFluidReaderLayout fits single-page mobile and 2-page desktop spreads within bounds', () => {
  const mobile = computeFluidReaderLayout(390, 844, 1);
  assert.equal(mobile.isMobile, true);
  assert.equal(mobile.canvasW <= 390, true);
  assert.equal(mobile.canvasH <= 844, true);

  const desktop = computeFluidReaderLayout(1440, 900, 1);
  assert.equal(desktop.isMobile, false);
  assert.equal(desktop.canvasW <= 1440, true);
  assert.equal(desktop.canvasH <= 900, true);
  assert.equal(desktop.pageW < desktop.pageH, true);
});

test('detectTtsSectionStyle classifies all 7 Kemendikbud textbook & English sections accurately', () => {
  assert.equal(
    detectTtsSectionStyle('Ayo Mengamati: Perhatikan gambar ekosistem sawah berikut ini dengan saksama.'),
    'instruction',
  );
  assert.equal(
    detectTtsSectionStyle('Ayo Membaca. Pada suatu hari, kancil berjalan menyusuri tepi sungai yang jernih.'),
    'story',
  );
  assert.equal(
    detectTtsSectionStyle('Ayo Bermain Peran\nBudi: Selamat pagi, Siti!\nSiti: Selamat pagi, mari belajar bersama.'),
    'dialogue',
  );
  assert.equal(
    detectTtsSectionStyle('Ayo Bernyanyi lagu anak daerah bersama teman-teman sekelas.'),
    'rhyme',
  );
  assert.equal(
    detectTtsSectionStyle('Uji Kompetensi. 1. Mengapa tumbuhan memerlukan cahaya matahari? 2. Apa fungsi akar?'),
    'quiz',
  );
  assert.equal(
    detectTtsSectionStyle('Rangkuman: • Fotosintesis terjadi di daun • Klorofil menyerap cahaya • Oksigen dilepaskan'),
    'summary',
  );
  assert.equal(
    detectTtsSectionStyle('Hello students! Look at the picture and read this short story carefully.', 'en'),
    'english',
  );
  assert.equal(
    detectTtsSectionStyle('This is an English practice chapter for elementary school students.', 'id'),
    'english',
  );
});

test('annotateTtsExpressionTags and buildGeminiTtsPayload insert lightweight tags and exact STYLE_PROMPTS', () => {
  const storyAnnotated = annotateTtsExpressionTags(
    'Ayo Membaca: Halo teman-teman! Tahukah kamu? Kancil menolong kura-kura. Pesan moral: Kita harus selalu tolong-menolong.',
    'story',
  );
  assert.equal(storyAnnotated.includes('Ayo Membaca. [short pause]'), true);
  assert.equal(storyAnnotated.includes('[cheerful]'), true);
  assert.equal(storyAnnotated.includes('[curious]'), true);
  assert.equal(storyAnnotated.includes('[gentle]'), true);

  const summaryPayload = buildGeminiTtsPayload(
    'Rangkuman:\n• Poin satu penting\n• Poin dua penting\n• Poin tiga penting',
    { bookLanguage: 'id' },
  );
  assert.equal(summaryPayload.styleKey, 'summary');
  assert.equal(summaryPayload.stylePrompt, STYLE_PROMPTS.summary);
  assert.equal(summaryPayload.annotatedText.includes('[short pause]'), true);
  assert.equal(summaryPayload.combinedPromptText.startsWith(STYLE_PROMPTS.summary), true);
  assert.equal(summaryPayload.language, 'id');
});

test('splitTextForNaturalSpeech adds longer pauses at sentence endings than commas', () => {
  const chunks = splitTextForNaturalSpeech('Halo teman-teman, mari membaca! Ini buku sejarah.');
  assert.equal(chunks.length, 3);
  assert.equal(chunks[0].text, 'Halo teman-teman,');
  assert.equal(chunks[0].pauseAfterMs, 110);
  assert.equal(chunks[1].text, 'mari membaca!');
  assert.equal(chunks[1].pauseAfterMs, 220);
  assert.equal(chunks[2].text, 'Ini buku sejarah.');
  assert.equal(chunks[2].pauseAfterMs, 220);
});

test('computeLevenshteinDistance and evaluateReadingFluency score WCPM and accuracy accurately', () => {
  assert.equal(computeLevenshteinDistance('kancil', 'kancil'), 0);
  assert.equal(computeLevenshteinDistance('kancil', 'kancik'), 1);

  const exact = evaluateReadingFluency(
    'Kancil berjalan di tepi sungai yang jernih.',
    'Kancil berjalan di tepi sungai yang jernih',
    30_000,
  );
  assert.equal(exact.accuracyPercent, 100);
  assert.equal(exact.correctWords, 7);
  assert.equal(exact.wcpm, 14);

  const partial = evaluateReadingFluency(
    'Kancil berjalan di tepi sungai yang jernih',
    'Kancil berlari di tepi kali',
    15_000,
  );
  assert.equal(partial.correctWords, 3);
  assert.equal(partial.wcpm, 12);
  assert.equal(partial.accuracyPercent > 40 && partial.accuracyPercent < 95, true);
});

test('computeFluidReaderLayout stretches full-width on mobile/tablet and preserves desktop fit', () => {
  const tablet = computeFluidReaderLayout(768, 1024, 1);
  assert.equal(tablet.isMobile, true);
  assert.equal(tablet.canvasW, 768);
  assert.equal(tablet.pageH > tablet.pageW, true);
});

test('parseRobotsTxtAndCheckAllowed enforces Disallow and Allow rules cleanly', () => {
  const robots = `
User-agent: *
Disallow: /private/
Disallow: /admin/
Allow: /private/public-book.pdf

User-agent: PustakaTerpaduBot
Disallow: /blocked-bot/
  `;

  assert.equal(
    parseRobotsTxtAndCheckAllowed(robots, 'https://example.org/buku/kelas10/matematika/bab1.pdf'),
    true,
  );
  assert.equal(
    parseRobotsTxtAndCheckAllowed(robots, 'https://example.org/blocked-bot/file.pdf'),
    false,
  );
  assert.equal(
    parseRobotsTxtAndCheckAllowed(robots, 'https://example.org/private/secret.pdf', 'OtherBot'),
    false,
  );
  assert.equal(
    parseRobotsTxtAndCheckAllowed(robots, 'https://example.org/private/public-book.pdf', 'OtherBot'),
    true,
  );
});

test('discoverCatalogLinksFromHtml traverses relative subfolder links and nested PDFs', () => {
  const html = `
    <html>
      <body>
        <a href="kelas10/matematika/">Folder Matematika Kelas 10</a>
        <a href="/buku/kelas10/matematika/bab1.pdf">Bab 1 PDF</a>
        <a href="fisika/bab2.pdf">Bab 2 PDF Relatif</a>
      </body>
    </html>
  `;
  const links = discoverCatalogLinksFromHtml(html, 'https://pustaka.example.org/buku/');
  assert.equal(
    links.pdfUrls.includes('https://pustaka.example.org/buku/kelas10/matematika/bab1.pdf'),
    true,
  );
  assert.equal(
    links.pdfUrls.includes('https://pustaka.example.org/buku/fisika/bab2.pdf'),
    true,
  );
  assert.equal(
    links.subfolderUrls.includes('https://pustaka.example.org/buku/kelas10/matematika/'),
    true,
  );
});

test('validateDoublePasswordInput rejects mismatched or empty double password confirmation', () => {
  assert.equal(validateDoublePasswordInput('', '').valid, false);
  assert.equal(validateDoublePasswordInput('Rahasia123', 'Rahasia456').valid, false);
  assert.equal(validateDoublePasswordInput('Rahasia123', 'Rahasia123').valid, true);
});

