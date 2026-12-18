export interface DigitalBook {
  id: string;
  title: string;
  author: string;
  genre: 'Fiksi' | 'Sains' | 'Sejarah' | 'Teknologi' | 'Sastra' | string;
  isbn: string;
  synopsis: string;
  coverUrl: string | null;
  accentColor: string;
  rating: number;
  publishedYear: number;
  totalPages: number;
  sourceUrl?: string;
  pdfUrl?: string | null;
  publisher?: string;
  language?: string;
  lastCheckedAt?: string | null;
  isLinkValid?: boolean | null;
  lastHttpStatus?: number | null;
  pages: string[];
}

export interface PhysicalBook {
  id: string;
  title: string;
  author: string;
  genre: string;
  isbn: string;
  shelfCode: string;
  totalCopies: number;
  availableCopies: number;
}

export interface LibraryUser {
  id: string;
  externalLmsId: string | null;
  fullName: string;
  email: string;
  role: 'admin' | 'librarian' | 'member';
}

export interface LoanRecord {
  id: string;
  userId: string;
  userName: string;
  bookPhysicalId: string;
  bookTitle: string;
  borrowedAt: string;
  dueDate: string;
  returnedAt: string | null;
  status: 'active' | 'returned' | 'overdue';
}

export interface ReservationRecord {
  id: string;
  userId: string;
  userName: string;
  bookPhysicalId: string;
  bookTitle: string;
  reservedAt: string;
  expiresAt: string;
  status: 'pending' | 'fulfilled' | 'cancelled';
}

export interface CmsStats {
  totalDigitalBooks: number;
  totalPhysicalBooks: number;
  totalPhysicalStock: number;
  availablePhysicalStock: number;
  totalMembers: number;
  activeLoans: number;
  overdueLoans: number;
  returnedLoans: number;
  pendingReservations: number;
  validPdfLinks: number;
  brokenPdfLinks: number;
  uncheckedPdfLinks: number;
}

export function isLoanOverdue(
  dueDateIso: string,
  referenceDateIso: string,
  returnedAt: string | null,
): boolean {
  if (returnedAt) return false;
  const due = new Date(`${dueDateIso.slice(0, 10)}T00:00:00Z`).getTime();
  const ref = new Date(`${referenceDateIso.slice(0, 10)}T00:00:00Z`).getTime();
  if (Number.isNaN(due) || Number.isNaN(ref)) return false;
  return ref > due;
}

export interface FlipbookSpread {
  leftPageIndex: number;
  rightPageIndex: number | null;
  totalSpreads: number;
}

export function getFlipbookSpread(totalPages: number, spreadIndex: number): FlipbookSpread {
  const safeTotal = Math.max(1, totalPages);
  const totalSpreads = Math.max(1, Math.ceil(safeTotal / 2));
  const clampedSpread = Math.min(Math.max(0, spreadIndex), totalSpreads - 1);
  const leftPageIndex = clampedSpread * 2;
  const rightPageIndex = leftPageIndex + 1 < safeTotal ? leftPageIndex + 1 : null;
  return { leftPageIndex, rightPageIndex, totalSpreads };
}

export interface MagazineBookSpread {
  isCover: boolean;
  leftPageIndex: number | null;
  rightPageIndex: number | null;
  totalSpreads: number;
  totalBookPages: number;
  displayLabel: string;
}

export function getMagazineBookSpread(
  contentPagesCount: number,
  spreadIndex: number,
): MagazineBookSpread {
  const safeContent = Math.max(1, contentPagesCount);
  const totalBookPages = safeContent + 1;
  const interiorSpreads = Math.max(1, Math.ceil(safeContent / 2));
  const totalSpreads = 1 + interiorSpreads;
  const clamped = Math.min(Math.max(0, spreadIndex), totalSpreads - 1);

  if (clamped === 0) {
    return {
      isCover: true,
      leftPageIndex: null,
      rightPageIndex: null,
      totalSpreads,
      totalBookPages,
      displayLabel: `1 / ${totalBookPages}`,
    };
  }

  const leftPageIndex = (clamped - 1) * 2;
  const rightPageIndex = leftPageIndex + 1 < safeContent ? leftPageIndex + 1 : null;
  const leftNum = leftPageIndex + 2;
  const rightNum = rightPageIndex !== null ? rightPageIndex + 2 : null;
  const displayLabel = rightNum
    ? `${leftNum} - ${rightNum} / ${totalBookPages}`
    : `${leftNum} / ${totalBookPages}`;

  return {
    isCover: false,
    leftPageIndex,
    rightPageIndex,
    totalSpreads,
    totalBookPages,
    displayLabel,
  };
}

export function easeInOutCubic(t: number): number {
  const x = Math.min(1, Math.max(0, t));
  return x < 0.5 ? 4 * x * x * x : 1 - Math.pow(-2 * x + 2, 3) / 2;
}

export interface PageTurnArc {
  eased: number;
  angle: number;
  projWidth: number;
  liftY: number;
  curlArch: number;
  isFirstHalf: boolean;
  shadowOpacity: number;
}

export function computePageTurnArc(progress: number, pageWidth: number): PageTurnArc {
  const eased = easeInOutCubic(progress);
  const angle = eased * Math.PI;
  const sinA = Math.sin(angle);
  return {
    eased,
    angle,
    projWidth: Math.max(4, Math.abs(Math.cos(angle)) * pageWidth),
    liftY: sinA * 26,
    curlArch: sinA * 18,
    isFirstHalf: eased <= 0.5,
    shadowOpacity: sinA * 0.28,
  };
}

export function computeBookStackLayers(
  spreadIndex: number,
  totalSpreads: number,
): { leftLayers: number; rightLayers: number } {
  const safeTotal = Math.max(1, totalSpreads);
  const clamped = Math.min(Math.max(0, spreadIndex), safeTotal - 1);
  const ratio = safeTotal <= 1 ? 0.5 : clamped / (safeTotal - 1);
  const leftLayers = Math.round(2 + ratio * 4);
  const rightLayers = Math.round(6 - ratio * 4);
  return { leftLayers, rightLayers };
}

export interface Point2D {
  x: number;
  y: number;
}

export interface CornerPeelGeometry {
  cornerPoint: Point2D;
  peelPoint: Point2D;
  midpoint: Point2D;
  normal: Point2D;
  foldDist: number;
  frontPoly: Point2D[];
  peeledPoly: Point2D[];
  backPoly: Point2D[];
  maxBackDepth: number;
}

/**
 * Clips a convex polygon against half-plane (n·p <= d) or (n·p >= d) using Sutherland-Hodgman.
 */
export function clipPolygonHalfPlane(
  poly: Point2D[],
  normal: Point2D,
  dist: number,
  keepSide: 'le' | 'ge',
): Point2D[] {
  if (poly.length === 0) return [];
  const sign = keepSide === 'le' ? -1 : 1;
  const evalSide = (p: Point2D) => sign * (normal.x * p.x + normal.y * p.y - dist);
  const out: Point2D[] = [];

  for (let i = 0; i < poly.length; i++) {
    const a = poly[i];
    const b = poly[(i + 1) % poly.length];
    const da = evalSide(a);
    const db = evalSide(b);
    const aIn = da >= -1e-6;
    const bIn = db >= -1e-6;

    if (aIn && bIn) {
      out.push(b);
    } else if (aIn && !bIn) {
      const t = da / (da - db);
      out.push({ x: a.x + t * (b.x - a.x), y: a.y + t * (b.y - a.y) });
    } else if (!aIn && bIn) {
      const t = da / (da - db);
      out.push({ x: a.x + t * (b.x - a.x), y: a.y + t * (b.y - a.y) });
      out.push(b);
    }
  }
  return out;
}

function clampToCircle(p: Point2D, center: Point2D, maxRadius: number): Point2D {
  const dx = p.x - center.x;
  const dy = p.y - center.y;
  const d = Math.hypot(dx, dy);
  if (d <= maxRadius || d === 0) return p;
  const scale = maxRadius / d;
  return { x: center.x + dx * scale, y: center.y + dy * scale };
}

/**
 * Computes physically constrained diagonal corner-peel fold geometry in page-local coordinates
 * where x = 0 is the bound spine and x = pageW (or -pageW for prev) is the outer edge.
 */
export function computeCornerPeelGeometry(
  pageW: number,
  pageH: number,
  progress: number,
  direction: 'next' | 'prev',
  corner: 'bottom' | 'top' = 'bottom',
  customTip?: Point2D | null,
): CornerPeelGeometry {
  const dirSign = direction === 'next' ? 1 : -1;
  const clampedP = Math.min(1, Math.max(0.001, progress));
  const eased = easeInOutCubic(clampedP);

  const cornerPoint: Point2D = {
    x: dirSign * pageW,
    y: corner === 'bottom' ? pageH : 0,
  };

  let rawTip: Point2D;
  if (customTip) {
    rawTip = { x: customTip.x, y: customTip.y };
  } else {
    const theta = eased * Math.PI;
    const peelX = dirSign * pageW * Math.cos(theta);
    // Natural upward (or downward for top corner) diagonal curl lift peaking around mid-sweep
    const liftAmp = pageH * 0.16 * Math.sin(theta);
    const peelY = corner === 'bottom' ? pageH - liftAmp : liftAmp;
    rawTip = { x: peelX, y: peelY };
  }

  // Enforce physical spine constraints so neither spine top (0,0) nor spine bottom (0,pageH) detaches
  const spineNear: Point2D = { x: 0, y: corner === 'bottom' ? pageH : 0 };
  const spineFar: Point2D = { x: 0, y: corner === 'bottom' ? 0 : pageH };
  const maxNear = Math.max(1, pageW - 0.5);
  const maxFar = Math.max(1, Math.hypot(pageW, pageH) - 0.5);

  let peelPoint = clampToCircle(rawTip, spineNear, maxNear);
  peelPoint = clampToCircle(peelPoint, spineFar, maxFar);
  peelPoint = clampToCircle(peelPoint, spineNear, maxNear);

  // Avoid degenerate zero vector if progress is tiny
  let dx = cornerPoint.x - peelPoint.x;
  let dy = cornerPoint.y - peelPoint.y;
  let len = Math.hypot(dx, dy);
  if (len < 1) {
    peelPoint = {
      x: cornerPoint.x - dirSign * 1.5,
      y: cornerPoint.y + (corner === 'bottom' ? -0.4 : 0.4),
    };
    dx = cornerPoint.x - peelPoint.x;
    dy = cornerPoint.y - peelPoint.y;
    len = Math.hypot(dx, dy);
  }

  const normal: Point2D = { x: dx / len, y: dy / len };
  const midpoint: Point2D = {
    x: (cornerPoint.x + peelPoint.x) * 0.5,
    y: (cornerPoint.y + peelPoint.y) * 0.5,
  };
  const foldDist = normal.x * midpoint.x + normal.y * midpoint.y;

  const pageRect: Point2D[] =
    direction === 'next'
      ? [
          { x: 0, y: 0 },
          { x: pageW, y: 0 },
          { x: pageW, y: pageH },
          { x: 0, y: pageH },
        ]
      : [
          { x: -pageW, y: 0 },
          { x: 0, y: 0 },
          { x: 0, y: pageH },
          { x: -pageW, y: pageH },
        ];

  const frontPoly = clipPolygonHalfPlane(pageRect, normal, foldDist, 'le');
  const peeledPoly = clipPolygonHalfPlane(pageRect, normal, foldDist, 'ge');

  const backPoly = peeledPoly.map((v) => {
    const dist = normal.x * v.x + normal.y * v.y - foldDist;
    return {
      x: v.x - 2 * dist * normal.x,
      y: v.y - 2 * dist * normal.y,
    };
  });

  let maxBackDepth = 1;
  for (const v of backPoly) {
    const depth = foldDist - (normal.x * v.x + normal.y * v.y);
    if (depth > maxBackDepth) maxBackDepth = depth;
  }

  return {
    cornerPoint,
    peelPoint,
    midpoint,
    normal,
    foldDist,
    frontPoly,
    peeledPoly,
    backPoly,
    maxBackDepth,
  };
}

export interface BookFilterOptions {
  genre?: string;
  language?: string;
  letter?: string;
  query?: string;
  sort?: 'featured' | 'az' | 'za' | 'year';
  page?: number;
  perPage?: number;
}

export interface PaginatedBooksResult {
  items: DigitalBook[];
  total: number;
  page: number;
  totalPages: number;
}

export function normalizeSearchText(input: string): string {
  return input
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .toLowerCase()
    .replace(/[^a-z0-9\s]/g, ' ')
    .replace(/\s+/g, ' ')
    .trim();
}

function buildTrigrams(text: string): Set<string> {
  const norm = normalizeSearchText(text);
  const trigrams = new Set<string>();
  if (!norm) return trigrams;
  const padded = `  ${norm} `;
  for (let i = 0; i <= padded.length - 3; i++) {
    trigrams.add(padded.slice(i, i + 3));
  }
  return trigrams;
}

export function computeTrigramSimilarity(a: string, b: string): number {
  const ta = buildTrigrams(a);
  const tb = buildTrigrams(b);
  if (ta.size === 0 || tb.size === 0) return 0;
  let intersection = 0;
  for (const gram of ta) {
    if (tb.has(gram)) intersection += 1;
  }
  const union = ta.size + tb.size - intersection;
  return union === 0 ? 0 : intersection / union;
}

const BILINGUAL_SYNONYMS: Record<string, string[]> = {
  kapal: ['ship', 'marine', 'maritime'],
  ship: ['kapal', 'maritim'],
  sejarah: ['history', 'historical'],
  history: ['sejarah'],
  teknologi: ['technology', 'engineering', 'komputer'],
  technology: ['teknologi', 'rekayasa'],
  sains: ['science', 'physics', 'biology', 'chemistry'],
  science: ['sains', 'ipa'],
  arsitektur: ['architecture', 'building', 'pavilion'],
  architecture: ['arsitektur'],
  sastra: ['literature', 'poetry', 'puisi'],
  literature: ['sastra'],
  kompilator: ['compiler'],
  compiler: ['kompilator'],
  optika: ['optics'],
  optics: ['optika'],
  kimia: ['chemistry'],
  chemistry: ['kimia'],
};

function expandQueryTerms(normQuery: string): string[] {
  const tokens = normQuery.split(' ').filter(Boolean);
  const expanded = new Set<string>([normQuery]);
  for (const tok of tokens) {
    expanded.add(tok);
    const syns = BILINGUAL_SYNONYMS[tok];
    if (syns) {
      for (const s of syns) expanded.add(s);
    }
  }
  return Array.from(expanded);
}

function scoreFuzzyMatch(query: string, fields: string[]): number {
  const normQuery = normalizeSearchText(query);
  if (!normQuery) return 1;
  const normJoined = normalizeSearchText(fields.join(' '));
  if (!normJoined) return 0;

  if (normJoined.includes(normQuery)) return 1;

  const expanded = expandQueryTerms(normQuery);
  for (const term of expanded) {
    if (term.length >= 3 && normJoined.includes(term)) {
      return 0.85;
    }
  }

  let best = computeTrigramSimilarity(normQuery, normJoined);
  const queryTokens = normQuery.split(' ').filter((t) => t.length >= 3);
  const fieldTokens = normJoined.split(' ').filter((t) => t.length >= 3);

  for (const qt of queryTokens) {
    for (const ft of fieldTokens) {
      const sim = computeTrigramSimilarity(qt, ft);
      if (sim > best) best = sim;
    }
  }

  return best;
}

export function searchPhysicalBooksFuzzy(
  books: PhysicalBook[],
  query: string,
): PhysicalBook[] {
  const trimmed = query.trim();
  if (!trimmed) return books.slice(0, 8);
  return books
    .map((book) => ({
      book,
      score: scoreFuzzyMatch(trimmed, [book.title, book.author, book.isbn, book.genre]),
    }))
    .filter((entry) => entry.score >= 0.28)
    .sort((a, b) => b.score - a.score)
    .map((entry) => entry.book)
    .slice(0, 8);
}

export function detectLanguageFromText(
  text: string,
  hint?: string | null,
): 'id' | 'en' | string {
  if (hint) {
    const h = hint.trim().toLowerCase();
    if (/^(id|ind|indonesia|indonesian)/.test(h)) return 'id';
    if (/^(en|eng|english|inggris)/.test(h)) return 'en';
  }

  const tokens = normalizeSearchText(text).split(' ').filter(Boolean);
  if (tokens.length === 0) return 'id';

  const idWords = new Set([
    'dan', 'yang', 'untuk', 'dengan', 'dari', 'pada', 'adalah', 'dalam', 'serta',
    'sebagai', 'atau', 'ini', 'itu', 'oleh', 'buku', 'kelas', 'panduan', 'bab',
    'bagian', 'halaman', 'sejarah', 'teknik', 'dasar', 'kurikulum', 'penerbit',
    'pustaka', 'membaca', 'siswa', 'guru',
  ]);
  const enWords = new Set([
    'the', 'and', 'for', 'with', 'from', 'that', 'this', 'are', 'was', 'were',
    'of', 'in', 'to', 'is', 'on', 'by', 'as', 'an', 'chapter', 'guide',
    'introduction', 'system', 'systems', 'principles', 'modern', 'book', 'page',
  ]);

  let idScore = 0;
  let enScore = 0;
  for (const tok of tokens) {
    if (idWords.has(tok)) idScore += 1;
    if (enWords.has(tok)) enScore += 1;
  }

  if (enScore > idScore && enScore >= 2) return 'en';
  if (idScore > 0) return 'id';
  if (enScore > 0) return 'en';
  return 'id';
}

export function filterAndSortDigitalBooks(
  books: DigitalBook[],
  options: BookFilterOptions,
): PaginatedBooksResult {
  const genre = options.genre?.trim() || 'Semua';
  const language = options.language?.trim() || 'Semua';
  const letter = options.letter?.trim().toUpperCase() || '';
  const query = options.query?.trim() || '';
  const sort = options.sort || 'az';
  const perPage = Math.max(1, options.perPage || 10);

  let filtered = books.filter((book) => {
    if (genre !== 'Semua' && book.genre.toLowerCase() !== genre.toLowerCase()) {
      return false;
    }
    const bookLang = (book.language || 'id').toLowerCase();
    if (language !== 'Semua' && bookLang !== language.toLowerCase()) {
      return false;
    }
    if (letter && letter !== 'SEMUA') {
      const firstChar = book.title.trim().charAt(0).toUpperCase();
      if (firstChar !== letter) {
        return false;
      }
    }
    if (query) {
      const score = scoreFuzzyMatch(query, [
        book.title,
        book.author,
        book.genre,
        book.isbn,
        book.synopsis,
      ]);
      if (score < 0.28) {
        return false;
      }
    }
    return true;
  });

  if (sort !== 'featured') {
    filtered = [...filtered].sort((a, b) => {
      if (sort === 'za') {
        return b.title.localeCompare(a.title, 'id');
      }
      if (sort === 'year') {
        return b.publishedYear - a.publishedYear;
      }
      return a.title.localeCompare(b.title, 'id');
    });
  }

  const total = filtered.length;
  const totalPages = Math.max(1, Math.ceil(total / perPage));
  const page = Math.min(Math.max(1, options.page || 1), totalPages);
  const start = (page - 1) * perPage;
  const items = filtered.slice(start, start + perPage);

  return { items, total, page, totalPages };
}

export interface ExtractedBookMetadata {
  title: string;
  author: string;
  genre: string;
  synopsis: string;
  coverUrl: string | null;
  pdfUrl?: string | null;
  isbn?: string;
  publisher?: string;
  publishedYear?: number;
  language?: string;
  pages?: string[];
}

export function isPrivateOrReservedIp(ip: string): boolean {
  const clean = ip.trim().toLowerCase().replace(/^\[|\]$/g, '');
  if (!clean) return true;

  // Handle IPv4-mapped IPv6 addresses like ::ffff:127.0.0.1
  const v4Mapped = clean.match(/^::ffff:(\d+\.\d+\.\d+\.\d+)$/i);
  const candidate = v4Mapped ? v4Mapped[1] : clean;

  // IPv4 literal check
  const v4Parts = candidate.split('.');
  if (v4Parts.length === 4 && v4Parts.every((p) => /^\d+$/.test(p))) {
    const nums = v4Parts.map((p) => Number(p));
    if (nums.some((n) => n < 0 || n > 255)) return true;
    const [a, b] = nums;
    if (a === 0) return true; // 0.0.0.0/8
    if (a === 10) return true; // 10.0.0.0/8
    if (a === 100 && b >= 64 && b <= 127) return true; // 100.64.0.0/10 CGNAT
    if (a === 127) return true; // 127.0.0.0/8 loopback
    if (a === 169 && b === 254) return true; // 169.254.0.0/16 link-local / metadata
    if (a === 172 && b >= 16 && b <= 31) return true; // 172.16.0.0/12
    if (a === 192 && b === 168) return true; // 192.168.0.0/16
    if (a === 192 && b === 0 && nums[2] === 0) return true;
    if (a === 198 && (b === 18 || b === 19)) return true; // benchmark
    if (a >= 224) return true; // multicast/reserved
    return false;
  }

  // IPv6 loopback, unspecified, ULA (fc00::/7), link-local (fe80::/10)
  if (clean === '::' || clean === '::1') return true;
  if (clean.startsWith('fc') || clean.startsWith('fd')) return true;
  if (/^fe[89ab][0-9a-f]/i.test(clean)) return true;
  if (clean.startsWith('::ffff:')) return true;
  return false;
}

export function isSafePublicHttpUrlSyntax(rawUrl: string): boolean {
  try {
    const parsed = new URL(rawUrl.trim());
    if (parsed.protocol !== 'http:' && parsed.protocol !== 'https:') return false;
    if (parsed.username || parsed.password) return false;
    const host = parsed.hostname.toLowerCase().replace(/^\[|\]$/g, '');
    if (!host) return false;
    if (
      host === 'localhost' ||
      host.endsWith('.localhost') ||
      host.endsWith('.local') ||
      host.endsWith('.internal') ||
      host === 'metadata.google.internal' ||
      host === 'metadata'
    ) {
      return false;
    }
    // Block numeric/hex single-int IP encodings or octal IPv4 forms
    if (/^\d+$/.test(host) || /^0x[0-9a-f]+$/i.test(host)) return false;
    // If literal IP, block private/reserved
    if (/^[0-9.]+$/.test(host) || host.includes(':')) {
      if (isPrivateOrReservedIp(host)) return false;
    }
    return true;
  } catch {
    return false;
  }
}

function readMetaTag(html: string, attrName: string): string | null {
  const escaped = attrName.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  const pattern = new RegExp(
    `<meta[^>]+(?:name|property)=["']${escaped}["'][^>]+content=["']([^"']+)["'][^>]*>|<meta[^>]+content=["']([^"']+)["'][^>]+(?:name|property)=["']${escaped}["'][^>]*>`,
    'i',
  );
  const match = html.match(pattern);
  const value = match?.[1] || match?.[2];
  return value ? value.trim() : null;
}

function resolveSafeUrl(candidate: string | null | undefined, baseUrl: string): string | null {
  if (!candidate) return null;
  const cleaned = candidate.trim();
  if (!cleaned) return null;
  try {
    const resolved = new URL(cleaned, baseUrl).toString();
    return isSafePublicHttpUrlSyntax(resolved) ? resolved : null;
  } catch {
    return null;
  }
}

export function mapSubjectToGenre(subjectOrTitle: string): string {
  const hay = subjectOrTitle.toLowerCase();
  if (/(teknik|kapal|informatika|komputer|rekayasa|mesin|elektro|prakarya|otomatis|otomotif|tik)/.test(hay)) {
    return 'Teknologi';
  }
  if (/(arsitektur|desain bangunan|tata kota)/.test(hay)) {
    return 'Arsitektur';
  }
  if (/(fisika|kimia|biologi|matematika|ipa\b|sains|alam|bumi|geografi)/.test(hay)) {
    return 'Sains';
  }
  if (/(sejarah|ips\b|ppkn|pancasila|kewarganegaraan|sosiologi|ekonomi)/.test(hay)) {
    return 'Sejarah';
  }
  if (/(sastra|bahasa|seni budaya|puisi|prosa|literasi)/.test(hay)) {
    return 'Sastra';
  }
  if (/(cerita|novel|fiksi|dongeng)/.test(hay)) {
    return 'Fiksi';
  }
  return 'Teknologi';
}

export interface KemendikdasmenClassification {
  isSibi: boolean;
  mode: 'single' | 'catalog';
  slug: string | null;
}

const SIBI_CATALOG_CATEGORY_SLUGS = new Set([
  'katalog',
  'daftar-katalog',
  'buku-kurikulum-merdeka',
  'buku-teks-k13',
  'buku-teks',
  'buku-nonteks',
  'buku-sekolah-penggerak',
  'pendidikan-khusus',
  'paud',
]);

export function classifyKemendikdasmenUrl(rawUrl: string): KemendikdasmenClassification {
  try {
    const parsed = new URL(rawUrl.trim());
    const host = parsed.hostname.toLowerCase();
    const isSibi =
      host === 'buku.kemendikdasmen.go.id' ||
      host === 'buku.kemendikbud.go.id' ||
      host.endsWith('.kemendikdasmen.go.id') && host.includes('buku');
    if (!isSibi) {
      return { isSibi: false, mode: 'single', slug: null };
    }

    const segments = parsed.pathname.split('/').filter(Boolean);
    if (segments.length === 0) {
      return { isSibi: true, mode: 'catalog', slug: null };
    }

    const last = segments[segments.length - 1].toLowerCase();
    if (segments[0].toLowerCase() === 'katalog') {
      if (segments.length === 1 || SIBI_CATALOG_CATEGORY_SLUGS.has(last)) {
        return { isSibi: true, mode: 'catalog', slug: null };
      }
      return { isSibi: true, mode: 'single', slug: segments[segments.length - 1] };
    }

    if (SIBI_CATALOG_CATEGORY_SLUGS.has(last)) {
      return { isSibi: true, mode: 'catalog', slug: null };
    }

    return { isSibi: true, mode: 'single', slug: segments[segments.length - 1] };
  } catch {
    return { isSibi: false, mode: 'single', slug: null };
  }
}

export interface ParsedSibiBook extends ExtractedBookMetadata {
  slug: string;
  sourceUrl: string;
}

function extractFourDigitYear(raw: unknown): number | null {
  if (typeof raw !== 'string' && typeof raw !== 'number') return null;
  const match = String(raw).match(/\b(19\d{2}|20\d{2})\b/);
  return match ? Number(match[1]) : null;
}

export function parseSibiBookRecord(
  record: Record<string, unknown>,
  webOrigin = 'https://buku.kemendikdasmen.go.id',
): ParsedSibiBook | null {
  const title = typeof record.title === 'string' ? record.title.trim() : '';
  const slug = typeof record.slug === 'string' ? record.slug.trim() : '';
  if (!title || !slug) return null;

  const rawAttachment = typeof record.attachment === 'string' ? record.attachment.trim() : '';
  const pdfUrl =
    rawAttachment && /\.pdf(\?|$)/i.test(rawAttachment) && isSafePublicHttpUrlSyntax(rawAttachment)
      ? rawAttachment
      : null;

  const rawImage = typeof record.image === 'string' ? record.image.trim() : '';
  const coverUrl = rawImage && isSafePublicHttpUrlSyntax(rawImage) ? rawImage : null;

  const writer = typeof record.writer === 'string' ? record.writer.trim() : '';
  const editor = typeof record.editor === 'string' ? record.editor.trim() : '';
  const publisher =
    typeof record.publisher === 'string' && record.publisher.trim()
      ? record.publisher.trim()
      : 'Pusat Perbukuan Kemendikdasmen';
  const author = writer || editor || publisher;

  const subjectRaw = typeof record.subject === 'string' ? record.subject.replace(/[_-]+/g, ' ').trim() : '';
  const level = typeof record.level === 'string' ? record.level.trim() : '';
  const schoolClass = typeof record.class === 'string' ? record.class.trim() : '';
  const curriculum = typeof record.curriculum === 'string' ? record.curriculum.trim() : '';
  const isbn =
    typeof record.isbn === 'string' && record.isbn.trim()
      ? record.isbn.trim()
      : `978-623-${Math.floor(100 + Math.random() * 899)}-0`;

  const publishedYear =
    extractFourDigitYear(record.published_year) ||
    extractFourDigitYear(record.edition) ||
    extractFourDigitYear(record.created_at) ||
    2024;

  const rawDesc = typeof record.description === 'string' ? record.description.trim() : '';
  const metaSummaryParts = [
    level ? `Jenjang ${level}` : '',
    schoolClass ? `Kelas ${schoolClass}` : '',
    curriculum ? `Kurikulum ${curriculum}` : '',
    subjectRaw ? `Bidang ${subjectRaw}` : '',
    `Penerbit: ${publisher}`,
  ].filter(Boolean);

  const synopsis = rawDesc
    ? `${rawDesc} (${metaSummaryParts.join(' · ')})`
    : `Buku resmi Sistem Informasi Perbukuan Indonesia (${metaSummaryParts.join(' · ')}).`;

  const chapters = Array.isArray(record.chapters)
    ? record.chapters
        .map((ch) => {
          if (!ch || typeof ch !== 'object') return '';
          const rec = ch as Record<string, unknown>;
          const num = typeof rec.chapter_number === 'string' ? rec.chapter_number.trim() : '';
          const ct = typeof rec.chapter_title === 'string' ? rec.chapter_title.trim() : '';
          return ct ? `${num ? `Bab ${num}: ` : ''}${ct}` : '';
        })
        .filter(Boolean)
    : [];

  const pages: string[] = [
    `${title}. Disusun oleh ${author} dan diterbitkan oleh ${publisher}. ${synopsis}`,
  ];
  if (chapters.length > 0) {
    pages.push(`Daftar Pokok Bahasan:\n${chapters.join(' • ')}`);
  } else {
    pages.push(
      `Identitas Katalog SIBI — ISBN ${isbn}. ${metaSummaryParts.join(', ')}. Edisi digital siap dibaca melalui Flipbook Kanvas 2D dan Text-to-Speech.`,
    );
  }

  const language = detectLanguageFromText(
    `${title} ${rawDesc} ${chapters.join(' ')}`,
    typeof record.language === 'string' ? record.language : null,
  );

  return {
    slug,
    sourceUrl: `${webOrigin.replace(/\/$/, '')}/katalog/${slug}`,
    title,
    author,
    genre: mapSubjectToGenre(`${subjectRaw} ${title}`),
    synopsis,
    coverUrl,
    pdfUrl,
    isbn,
    publisher,
    publishedYear,
    language,
    pages,
  };
}

export function discoverCatalogLinksFromHtml(
  html: string,
  baseUrl: string,
): { pdfUrls: string[]; detailPageUrls: string[]; subfolderUrls: string[] } {
  const pdfSet = new Set<string>();
  const detailSet = new Set<string>();
  const subfolderSet = new Set<string>();
  let baseParsed: URL | null = null;
  try {
    baseParsed = new URL(baseUrl);
  } catch {
    return { pdfUrls: [], detailPageUrls: [], subfolderUrls: [] };
  }

  const baseDir = baseParsed.pathname.endsWith('/')
    ? baseParsed.pathname
    : `${baseParsed.pathname.replace(/\/[^/]*$/, '')}/`;

  const hrefRegex = /<(?:a|iframe|embed|source)\b[^>]+(?:href|src)=["']([^"'#]+)["'][^>]*>/gi;
  let match: RegExpExecArray | null;
  while ((match = hrefRegex.exec(html)) !== null) {
    const rawHref = match[1]?.trim();
    if (!rawHref || /^(mailto:|tel:|javascript:|data:)/i.test(rawHref)) continue;
    const resolved = resolveSafeUrl(rawHref, baseUrl);
    if (!resolved) continue;

    if (/\.pdf(\?|$)/i.test(resolved)) {
      pdfSet.add(resolved);
      continue;
    }

    try {
      const targetUrl = new URL(resolved);
      if (targetUrl.hostname !== baseParsed.hostname) continue;
      if (targetUrl.pathname === baseParsed.pathname) continue;
      if (/\.(css|js|mjs|png|jpe?g|gif|svg|webp|ico|woff2?|ttf|json|xml)(\?|$)/i.test(targetUrl.pathname)) {
        continue;
      }
      if (/\/(login|register|cart|privacy|terms|contact|about|faq)\b/i.test(targetUrl.pathname)) {
        continue;
      }

      const isSubfolderPath =
        targetUrl.pathname.endsWith('/') &&
        targetUrl.pathname.startsWith(baseDir) &&
        targetUrl.pathname.length > baseDir.length;
      const isBookSubfolder =
        /\/(buku|kelas[^/]*|materi|modul|bab[^/]*|koleksi|arsip|pustaka|dokumen)\//i.test(
          targetUrl.pathname,
        );

      if (isSubfolderPath || isBookSubfolder) {
        subfolderSet.add(resolved);
      }

      if (/\/(katalog|catalog|book|buku|detail|item|record|view|read)\b/i.test(targetUrl.pathname)) {
        detailSet.add(resolved);
      }
    } catch {
      // ignore invalid URL
    }
  }

  return {
    pdfUrls: Array.from(pdfSet).slice(0, 48),
    detailPageUrls: Array.from(detailSet).slice(0, 24),
    subfolderUrls: Array.from(subfolderSet).slice(0, 24),
  };
}

export function extractMetadataFromHtml(html: string, sourceUrl: string): ExtractedBookMetadata {
  // Parse JSON-LD Book/CreativeWork if present
  let ldTitle = '';
  let ldAuthor = '';
  let ldIsbn = '';
  let ldDesc = '';
  let ldImage = '';
  let ldPdf = '';
  let ldPublisher = '';

  const ldRegex = /<script[^>]+type=["']application\/ld\+json["'][^>]*>([\s\S]*?)<\/script>/gi;
  let ldMatch: RegExpExecArray | null;
  while ((ldMatch = ldRegex.exec(html)) !== null) {
    try {
      const parsed = JSON.parse(ldMatch[1].trim()) as Record<string, unknown> | Array<Record<string, unknown>>;
      const items = Array.isArray(parsed) ? parsed : [parsed];
      for (const item of items) {
        const typeVal = String(item['@type'] || '');
        if (!/(Book|CreativeWork|ScholarlyArticle|PublicationIssue)/i.test(typeVal)) continue;
        if (!ldTitle && typeof item.name === 'string') ldTitle = item.name.trim();
        if (!ldDesc && typeof item.description === 'string') ldDesc = item.description.trim();
        if (!ldIsbn && typeof item.isbn === 'string') ldIsbn = item.isbn.trim();
        if (!ldImage && typeof item.image === 'string') ldImage = item.image.trim();
        if (!ldAuthor && item.author) {
          if (typeof item.author === 'string') ldAuthor = item.author.trim();
          else if (typeof item.author === 'object' && 'name' in item.author) {
            ldAuthor = String((item.author as Record<string, unknown>).name || '').trim();
          }
        }
        if (!ldPublisher && item.publisher && typeof item.publisher === 'object' && 'name' in item.publisher) {
          ldPublisher = String((item.publisher as Record<string, unknown>).name || '').trim();
        }
        if (!ldPdf && item.encoding && typeof item.encoding === 'object') {
          const enc = item.encoding as Record<string, unknown>;
          if (typeof enc.contentUrl === 'string' && /\.pdf(\?|$)/i.test(enc.contentUrl)) {
            ldPdf = enc.contentUrl.trim();
          }
        }
      }
    } catch {
      // Ignore malformed JSON-LD blocks
    }
  }

  const titleMatch = html.match(/<title[^>]*>([^<]+)<\/title>/i);
  const h1Match = html.match(/<h1[^>]*>([^<]+)<\/h1>/i);
  const ogTitle = readMetaTag(html, 'og:title');
  const rawHtmlTitle = titleMatch?.[1]?.trim() || '';
  const title = (
    ldTitle ||
    ogTitle ||
    h1Match?.[1]?.trim() ||
    rawHtmlTitle ||
    'Monograf Digital Terindeks'
  ).trim();

  const author =
    ldAuthor ||
    readMetaTag(html, 'author') ||
    readMetaTag(html, 'citation_author') ||
    'Kontributor Akademik';

  const keywords = readMetaTag(html, 'keywords');
  const rawGenre = keywords?.split(',')[0]?.trim();
  const knownGenres = ['Fiksi', 'Sains', 'Sejarah', 'Teknologi', 'Sastra', 'Arsitektur'];
  const matchedGenre = knownGenres.find(
    (g) => rawGenre && g.toLowerCase() === rawGenre.toLowerCase(),
  );
  const genre = matchedGenre || mapSubjectToGenre(`${keywords || ''} ${title}`);

  const synopsis =
    ldDesc ||
    readMetaTag(html, 'og:description') ||
    readMetaTag(html, 'description') ||
    `Metadata pustaka diekstrak secara otomatis dari ${sourceUrl}.`;

  const coverUrl = resolveSafeUrl(ldImage || readMetaTag(html, 'og:image'), sourceUrl);

  const metaPdf =
    ldPdf ||
    readMetaTag(html, 'citation_pdf_url') ||
    discoverCatalogLinksFromHtml(html, sourceUrl).pdfUrls[0] ||
    null;
  const pdfUrl = resolveSafeUrl(metaPdf, sourceUrl);
  const isbn = ldIsbn || readMetaTag(html, 'citation_isbn') || undefined;
  const htmlLangMatch = html.match(/<html[^>]+lang=["']([^"']+)["']/i);
  const ogLocale = readMetaTag(html, 'og:locale');
  const language = detectLanguageFromText(
    `${title} ${synopsis}`,
    htmlLangMatch?.[1] || ogLocale || null,
  );

  return {
    title,
    author,
    genre,
    synopsis,
    coverUrl,
    pdfUrl,
    isbn,
    publisher: ldPublisher || undefined,
    language,
  };
}

export const IDLE_RANDOM_BOOK_DELAY_MS = 5_000;
export const IDLE_RANDOM_BOOK_OPEN_DURATION_MS = 3_600;

export interface EnvironmentProbe {
  maxTouchPoints?: number;
  coarsePointer?: boolean;
  userAgent?: string;
  innerWidth?: number;
}

export function isTouchOrTabletEnvironment(probe: EnvironmentProbe): boolean {
  const maxTouch = probe.maxTouchPoints ?? 0;
  const coarse = Boolean(probe.coarsePointer);
  const ua = (probe.userAgent ?? '').toLowerCase();
  const width = probe.innerWidth ?? 1440;

  if (coarse || maxTouch > 0) return true;
  if (/(android|ipad|tablet|mobile|silk|kindle|playbook)/i.test(ua)) return true;
  if (width > 0 && width <= 1024) return true;
  return false;
}

export function pickRandomBookId(
  books: ReadonlyArray<{ id: string }>,
  previousBookId: string | null = null,
  randomFn: () => number = Math.random,
): string | null {
  if (books.length === 0) return null;
  if (books.length === 1) return books[0].id;
  const candidates = previousBookId
    ? books.filter((b) => b.id !== previousBookId)
    : books;
  const pool = candidates.length > 0 ? candidates : books;
  const rawIndex = Math.floor(Math.max(0, Math.min(0.999999, randomFn())) * pool.length);
  return pool[rawIndex]?.id ?? pool[0].id;
}

export type ParsedAppRoute =
  | { kind: 'home' }
  | { kind: 'loans' }
  | { kind: 'login' }
  | { kind: 'admin' }
  | { kind: 'librarian' }
  | { kind: 'read'; bookId: string; isEmbed: false }
  | { kind: 'embed'; bookId: string; isEmbed: true };

export function parseAppRoute(pathname: string): ParsedAppRoute {
  const clean = pathname.replace(/\/+$/, '') || '/';
  if (clean === '/loans') return { kind: 'loans' };
  if (clean === '/admin') return { kind: 'admin' };
  if (clean === '/librarian') return { kind: 'librarian' };
  if (clean === '/login') return { kind: 'login' };

  const readMatch = clean.match(/^\/read\/([^/]+)$/);
  if (readMatch) {
    return { kind: 'read', bookId: decodeURIComponent(readMatch[1]), isEmbed: false };
  }

  const embedMatch = clean.match(/^\/embed\/(?:book\/)?([^/]+)$/);
  if (embedMatch) {
    return { kind: 'embed', bookId: decodeURIComponent(embedMatch[1]), isEmbed: true };
  }

  return { kind: 'home' };
}

export interface FluidReaderLayout {
  isMobile: boolean;
  pageW: number;
  pageH: number;
  pageTopMargin: number;
  canvasW: number;
  canvasH: number;
}

export function computeFluidReaderLayout(
  viewportWidth: number,
  viewportHeight: number,
  zoom = 1,
): FluidReaderLayout {
  const safeW = Math.max(320, viewportWidth);
  const safeH = Math.max(420, viewportHeight);
  const safeZoom = Math.min(1.4, Math.max(0.75, zoom));
  const isMobile = safeW < 1024;
  const aspectPerPage = 0.72;

  if (isMobile) {
    // Stretch full-width on mobile/tablet so PDF text renders large and scrolls vertically without letterboxing
    const pageTopMargin = 8;
    const horizontalPad = 8;
    const canvasW = Math.round(safeW * safeZoom);
    const pageW = Math.max(280, canvasW - horizontalPad);
    const pageH = Math.round(pageW / aspectPerPage);
    const canvasH = pageH + pageTopMargin * 2;
    return {
      isMobile,
      pageW,
      pageH,
      pageTopMargin,
      canvasW,
      canvasH,
    };
  }

  const tabReserve = 28;
  const maxBookW = safeW * 0.94 * safeZoom;
  const maxBookH = safeH * 0.88 * safeZoom;

  const rawPageH = Math.min(maxBookH, (maxBookW - tabReserve) / (aspectPerPage * 2));
  const pageH = Math.max(280, Math.round(rawPageH));
  const pageW = Math.round(pageH * aspectPerPage);
  const pageTopMargin = 20;
  const canvasW = pageW * 2 + 64;
  const canvasH = pageH + pageTopMargin * 2;

  return {
    isMobile,
    pageW,
    pageH,
    pageTopMargin,
    canvasW,
    canvasH,
  };
}

export type TtsSectionStyleKey =
  | 'instruction'
  | 'story'
  | 'dialogue'
  | 'rhyme'
  | 'quiz'
  | 'summary'
  | 'english';

export const STYLE_PROMPTS: Record<TtsSectionStyleKey, string> = {
  instruction:
    'Speak in Indonesian like a warm, patient, and encouraging elementary teacher. Pronounce every word clearly at a comfortable pace for children.',
  story:
    "Read this Indonesian children's story with a lively, warm, and expressive storyteller voice. Vary the intonation gently for character dialogue.",
  dialogue:
    "Read this Indonesian children's dialogue playfully and naturally, shifting tone slightly to distinguish between different speakers.",
  rhyme:
    "Read this Indonesian children's rhyme rhythmically, cheerfully, and expressively with gentle pauses at the end of each line.",
  quiz:
    'Read this Indonesian quiz question clearly and calmly with a slight upward inflection at the end, pausing briefly for the student to think.',
  summary:
    'Read this Indonesian summary steadily and clearly, pausing briefly between bullet points so students can easily memorize key facts.',
  english:
    'Speak in English like a friendly, patient teacher for young learners. Articulate words clearly at a moderate, easy-to-follow pace.',
};

export const TTS_STYLE_LABELS_ID: Record<TtsSectionStyleKey, string> = {
  instruction: 'Penjelasan Guru',
  story: 'Cerita & Dongeng',
  dialogue: 'Dialog Tokoh',
  rhyme: 'Puisi & Lagu',
  quiz: 'Soal & Kuis',
  summary: 'Rangkuman',
  english: 'Bahasa Inggris',
};

const TTS_SECTION_HEADER_RE =
  /^(Ayo\s+(?:Membaca|Mengamati|Berlatih|Bermain\s+Peran|Bernyanyi|Berkreasi|Mencoba|Berdiskusi|Menulis|Cari\s+Tahu)|Uji\s+Kompetensi|Latihan\s+Soal|Evaluasi|Rangkuman|Ringkasan|Daftar\s+Kosakata|Pesan\s+Moral|Pendahuluan|Bab\s+\d+)\b[:.]?\s*/i;

export function detectTtsSectionStyle(
  rawText: string,
  bookLanguage?: string | null,
  bookGenre?: string | null,
): TtsSectionStyleKey {
  const clean = rawText.replace(/\s+/g, ' ').trim();
  const textLang = detectLanguageFromText(clean);
  const hintIsEnglish = Boolean(bookLanguage && /^en/i.test(bookLanguage.trim()));
  const hintIsIndonesian = Boolean(bookLanguage && /^id/i.test(bookLanguage.trim()));

  if (textLang === 'en' || (hintIsEnglish && textLang !== 'id') || (hintIsEnglish && clean.length < 40)) {
    return 'english';
  }
  if (!hintIsIndonesian && /\b(english\s+for|let's\s+(?:read|sing|listen|practice))\b/i.test(clean)) {
    return 'english';
  }

  // 1. Dialog / Percakapan Antar Tokoh
  if (/\b(ayo\s+bermain\s+peran|percakapan|dialog|bermain\s+peran|komik\s+edukasi)\b/i.test(clean)) {
    return 'dialogue';
  }
  const speakerMatches = Array.from(
    rawText.matchAll(/(?:^|\n|\s)([A-Z][a-z]{1,15}(?:\s+[A-Z][a-z]{1,12})?)\s*:\s+(?=[^\d/])/g),
  )
    .map((m) => m[1].toLowerCase())
    .filter(
      (name) =>
        !['bab', 'halaman', 'catatan', 'tujuan', 'sumber', 'petunjuk', 'contoh', 'langkah', 'soal', 'jawaban'].includes(
          name,
        ),
    );
  if (speakerMatches.length >= 2 && new Set(speakerMatches).size >= 2) {
    return 'dialogue';
  }

  // 2. Puisi, Pantun, & Lagu Anak
  if (/\b(ayo\s+bernyanyi|ayo\s+berkreasi|puisi|pantun|lagu\s+anak|syair|sajak|berdendang|nada\s+dasar)\b/i.test(clean)) {
    return 'rhyme';
  }
  const shortLines = rawText
    .split(/\r?\n/)
    .map((l) => l.trim())
    .filter(Boolean);
  if (
    shortLines.length >= 4 &&
    shortLines.every((l) => l.length <= 52 && !/^([•\-*]|\d+\.)\s+/.test(l))
  ) {
    return 'rhyme';
  }

  // 3. Soal Latihan, Kuis, & Evaluasi
  if (
    /\b(uji\s+kompetensi|soal\s+latihan|latihan\s+soal|evaluasi|kuis|pertanyaan|jawablah|pilihan\s+ganda|asesmen|isilah\s+titik)\b/i.test(
      clean,
    )
  ) {
    return 'quiz';
  }
  const questionCount = (clean.match(/\?/g) || []).length;
  const hasMultipleChoice = /\ba\.\s+.+\bb\.\s+/i.test(clean);
  if (questionCount >= 2 || hasMultipleChoice) {
    return 'quiz';
  }

  // 4. Rangkuman & Poin Penting
  if (/\b(rangkuman|ringkasan|kesimpulan|intisari|poin\s+penting|daftar\s+kosakata|glosarium|kata\s+kunci)\b/i.test(clean)) {
    return 'summary';
  }
  const bulletCount = (rawText.match(/(?:^|\n|\s)(?:•|-\s+|\*\s+)/g) || []).length;
  if (bulletCount >= 3) {
    return 'summary';
  }

  // 5. Bacaan Cerita & Dongeng
  if (
    /\b(ayo\s+membaca|dongeng|cerita\s+rakyat|cerpen|fabel|kisah|legenda|hikayat|alkisah|pada\s+suatu\s+hari|dahulu\s+kala|suatu\s+ketika)\b/i.test(
      clean,
    )
  ) {
    return 'story';
  }
  const normGenre = (bookGenre || '').toLowerCase();
  if ((normGenre === 'fiksi' || normGenre === 'sastra') && !/\b(ayo\s+mengamati|ayo\s+berlatih)\b/i.test(clean)) {
    return 'story';
  }
  if ((clean.match(/["“][^"”]{4,}["”]/g) || []).length >= 2) {
    return 'story';
  }

  // 6. Materi Penjelasan & Instruksi (default)
  return 'instruction';
}

export function annotateTtsExpressionTags(
  rawText: string,
  styleKey: TtsSectionStyleKey,
  maxChars = 2400,
): string {
  const truncated = rawText.trim().slice(0, maxChars);
  if (!truncated) return '';

  // Normalize line-by-line so bullet lists and section headers stay clean
  let text = truncated
    .replace(/\r\n/g, '\n')
    .replace(/[ \t]+/g, ' ')
    .trim();

  // Add [short pause] after Kemendikbud section headers
  text = text.replace(TTS_SECTION_HEADER_RE, (match, heading: string) => {
    const cleanHead = heading.replace(/[:.\s]+$/, '');
    return `${cleanHead}. [short pause] `;
  });

  // Pause gently between bullet points or numbered summary items
  text = text
    .replace(/\s*•\s*/g, '. [short pause] ')
    .replace(/\n\s*[-*]\s+/g, '. [short pause] ')
    .replace(/\n+/g, ' ');

  if (styleKey !== 'english') {
    // [curious] for curiosity-trigger questions like "Tahukah kamu?"
    if (!text.includes('[curious]')) {
      text = text.replace(
        /\b(Tahukah\s+(?:kamu|kalian)\s*\?|Pernahkah\s+(?:kamu|kalian)[^?]*\?)/i,
        '[curious] $1',
      );
    }

    // [cheerful] for opening greetings or encouraging sentences
    if (!text.includes('[cheerful]')) {
      text = text.replace(
        /\b(Halo\s+(?:teman-teman|adik-adik|anak-anak|sahabat)[^.!?]*[.!?]|Selamat\s+(?:pagi|siang|sore|belajar)[^.!?]*[.!?]|Ayo\s+semangat[^.!?]*[.!?]|Hebat\s+sekali[^.!?]*[.!?])/i,
        '[cheerful] $1',
      );
    }

    // [gentle] for moral advice in stories / folk tales
    if (!text.includes('[gentle]')) {
      text = text.replace(
        /\b((?:Pesan\s+moral|Hikmah|Keteladanan)\s*[:.]?\s*[^.!?]+[.!?]|(?:Kita\s+harus\s+selalu|Jadilah\s+anak\s+yang|Sejak\s+saat\s+itu)[^.!?]+[.!?])/i,
        '[gentle] $1',
      );
    }
  }

  return text
    .replace(/\.\s*\.\s*\[short pause\]/g, '. [short pause]')
    .replace(/(\[short pause\]\s*){2,}/g, '[short pause] ')
    .replace(/^\.\s*\[short pause\]\s*/, '')
    .replace(/\s+/g, ' ')
    .trim();
}

export interface GeminiTtsPayload {
  styleKey: TtsSectionStyleKey;
  stylePrompt: string;
  annotatedText: string;
  combinedPromptText: string;
  language: 'id' | 'en';
}

export function buildGeminiTtsPayload(
  rawText: string,
  options: { bookLanguage?: string | null; bookGenre?: string | null; maxChars?: number } = {},
): GeminiTtsPayload {
  const styleKey = detectTtsSectionStyle(rawText, options.bookLanguage, options.bookGenre);
  const stylePrompt = STYLE_PROMPTS[styleKey];
  const annotatedText = annotateTtsExpressionTags(rawText, styleKey, options.maxChars ?? 2400);
  const combinedPromptText = annotatedText ? `${stylePrompt}\n\n${annotatedText}` : stylePrompt;
  return {
    styleKey,
    stylePrompt,
    annotatedText,
    combinedPromptText,
    language: styleKey === 'english' ? 'en' : 'id',
  };
}

export interface SpeechChunk {
  text: string;
  pauseAfterMs: number;
}

export function splitTextForNaturalSpeech(rawText: string, maxChars = 4000): SpeechChunk[] {
  const cleaned = rawText
    .replace(/\[(?:cheerful|gentle|curious|short pause)\]/gi, ' ')
    .replace(/\r?\n+/g, '. ')
    .replace(/\s+/g, ' ')
    .trim()
    .slice(0, maxChars);

  if (!cleaned) return [];

  const rawParts = cleaned.split(/(?<=[.!?,;:])\s+/);
  const chunks: SpeechChunk[] = [];
  for (const part of rawParts) {
    const piece = part.trim();
    if (!piece) continue;
    const lastChar = piece.charAt(piece.length - 1);
    const pauseAfterMs =
      lastChar === '.' || lastChar === '!' || lastChar === '?'
        ? 220
        : lastChar === ',' || lastChar === ';' || lastChar === ':'
          ? 110
          : 80;
    chunks.push({ text: piece, pauseAfterMs });
  }
  return chunks;
}

export function computeLevenshteinDistance(a: string, b: string): number {
  const m = a.length;
  const n = b.length;
  if (m === 0) return n;
  if (n === 0) return m;

  let prev = new Array<number>(n + 1);
  let curr = new Array<number>(n + 1);
  for (let j = 0; j <= n; j++) prev[j] = j;

  for (let i = 1; i <= m; i++) {
    curr[0] = i;
    const ca = a.charCodeAt(i - 1);
    for (let j = 1; j <= n; j++) {
      const cost = ca === b.charCodeAt(j - 1) ? 0 : 1;
      curr[j] = Math.min(prev[j] + 1, curr[j - 1] + 1, prev[j - 1] + cost);
    }
    const tmp = prev;
    prev = curr;
    curr = tmp;
  }

  return prev[n];
}

export interface ReadingFluencyMetrics {
  totalReferenceWords: number;
  spokenWordCount: number;
  correctWords: number;
  levenshteinDistance: number;
  accuracyPercent: number;
  wcpm: number;
}

export function evaluateReadingFluency(
  referenceText: string,
  spokenTranscript: string,
  elapsedMs: number,
): ReadingFluencyMetrics {
  const normRef = normalizeSearchText(referenceText);
  const normSpoken = normalizeSearchText(spokenTranscript);

  const refWords = normRef ? normRef.split(' ').filter(Boolean) : [];
  const spokenWords = normSpoken ? normSpoken.split(' ').filter(Boolean) : [];

  if (refWords.length === 0 || spokenWords.length === 0) {
    return {
      totalReferenceWords: refWords.length,
      spokenWordCount: spokenWords.length,
      correctWords: 0,
      levenshteinDistance: normRef.length,
      accuracyPercent: 0,
      wcpm: 0,
    };
  }

  // Compare spoken prefix against same-length slice of reference so live interim evaluation scales fairly
  const comparedRefWords = refWords.slice(0, Math.max(spokenWords.length, 1));
  const comparedRefJoined = comparedRefWords.join(' ');
  const spokenJoined = spokenWords.join(' ');

  const charDistance = computeLevenshteinDistance(comparedRefJoined, spokenJoined);
  const maxLen = Math.max(comparedRefJoined.length, spokenJoined.length, 1);
  const accuracyRatio = Math.max(0, 1 - charDistance / maxLen);
  const accuracyPercent = Math.round(accuracyRatio * 100);

  // Count matching words cleanly using multiset overlap
  const refFreq = new Map<string, number>();
  for (const w of comparedRefWords) {
    refFreq.set(w, (refFreq.get(w) ?? 0) + 1);
  }
  let correctWords = 0;
  for (const w of spokenWords) {
    const remaining = refFreq.get(w) ?? 0;
    if (remaining > 0) {
      correctWords += 1;
      refFreq.set(w, remaining - 1);
    }
  }

  const safeElapsedMin = elapsedMs >= 1000 ? elapsedMs / 60_000 : 1 / 60;
  const wcpm = elapsedMs >= 1000 ? Math.round(correctWords / safeElapsedMin) : 0;

  return {
    totalReferenceWords: refWords.length,
    spokenWordCount: spokenWords.length,
    correctWords,
    levenshteinDistance: charDistance,
    accuracyPercent,
    wcpm,
  };
}

export function parseRobotsTxtAndCheckAllowed(
  robotsTxt: string,
  targetUrlOrPath: string,
  userAgent = 'PustakaTerpaduBot',
): boolean {
  if (!robotsTxt || !robotsTxt.trim()) return true;

  let pathWithQuery = '/';
  try {
    if (/^https?:\/\//i.test(targetUrlOrPath)) {
      const parsed = new URL(targetUrlOrPath);
      pathWithQuery = `${parsed.pathname}${parsed.search}`;
    } else {
      pathWithQuery = targetUrlOrPath.startsWith('/') ? targetUrlOrPath : `/${targetUrlOrPath}`;
    }
  } catch {
    pathWithQuery = '/';
  }

  interface RobotsGroup {
    agents: string[];
    rules: Array<{ allow: boolean; pattern: string }>;
  }

  const groups: RobotsGroup[] = [];
  let currentGroup: RobotsGroup | null = null;
  let seenRuleInGroup = false;

  for (const rawLine of robotsTxt.split(/\r?\n/)) {
    const noComment = rawLine.replace(/#.*$/, '').trim();
    if (!noComment) {
      if (seenRuleInGroup) {
        currentGroup = null;
        seenRuleInGroup = false;
      }
      continue;
    }
    const colonIdx = noComment.indexOf(':');
    if (colonIdx <= 0) continue;
    const directive = noComment.slice(0, colonIdx).trim().toLowerCase();
    const value = noComment.slice(colonIdx + 1).trim();

    if (directive === 'user-agent') {
      if (!currentGroup || seenRuleInGroup) {
        currentGroup = { agents: [], rules: [] };
        groups.push(currentGroup);
        seenRuleInGroup = false;
      }
      currentGroup.agents.push(value.toLowerCase());
    } else if ((directive === 'disallow' || directive === 'allow') && currentGroup) {
      seenRuleInGroup = true;
      if (value) {
        currentGroup.rules.push({ allow: directive === 'allow', pattern: value });
      }
    }
  }

  const botLower = userAgent.toLowerCase();
  const specificGroups = groups.filter((g) =>
    g.agents.some((a) => a !== '*' && botLower.includes(a)),
  );
  const matchingGroups =
    specificGroups.length > 0
      ? specificGroups
      : groups.filter((g) => g.agents.includes('*'));

  if (matchingGroups.length === 0) return true;

  let bestMatchLen = -1;
  let bestAllow = true;

  for (const grp of matchingGroups) {
    for (const rule of grp.rules) {
      const escaped = rule.pattern
        .replace(/[.+?^${}()|[\]\\]/g, '\\$&')
        .replace(/\*/g, '.*');
      const anchored = rule.pattern.endsWith('$')
        ? `^${escaped.slice(0, -2)}$`
        : `^${escaped}`;
      try {
        const re = new RegExp(anchored);
        if (re.test(pathWithQuery)) {
          const specificity = rule.pattern.replace(/\*/g, '').length;
          if (specificity > bestMatchLen || (specificity === bestMatchLen && rule.allow)) {
            bestMatchLen = specificity;
            bestAllow = rule.allow;
          }
        }
      } catch {
        if (pathWithQuery.startsWith(rule.pattern)) {
          const specificity = rule.pattern.length;
          if (specificity > bestMatchLen || (specificity === bestMatchLen && rule.allow)) {
            bestMatchLen = specificity;
            bestAllow = rule.allow;
          }
        }
      }
    }
  }

  return bestAllow;
}

export function validateDoublePasswordInput(
  passwordOne: string,
  passwordTwo: string,
): { valid: boolean; error: string | null } {
  const p1 = passwordOne.trim();
  const p2 = passwordTwo.trim();
  if (!p1 || !p2) {
    return { valid: false, error: 'Kedua kolom password konfirmasi wajib diisi.' };
  }
  if (p1 !== p2) {
    return { valid: false, error: 'Password pertama dan konfirmasi password tidak cocok.' };
  }
  return { valid: true, error: null };
}


