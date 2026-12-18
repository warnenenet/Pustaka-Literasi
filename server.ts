import crypto from 'node:crypto';
import dns from 'node:dns/promises';
import fs from 'node:fs';
import path from 'node:path';
import { Readable } from 'node:stream';
import { fileURLToPath } from 'node:url';
import { GoogleGenAI } from '@google/genai';
import express, { type NextFunction, type Request, type Response } from 'express';
import { createServer as createViteServer } from 'vite';
import {
  STYLE_PROMPTS,
  buildGeminiTtsPayload,
  classifyKemendikdasmenUrl,
  detectLanguageFromText,
  discoverCatalogLinksFromHtml,
  extractMetadataFromHtml,
  filterAndSortDigitalBooks,
  isLoanOverdue,
  isPrivateOrReservedIp,
  isSafePublicHttpUrlSyntax,
  mapSubjectToGenre,
  normalizeSearchText,
  parseRobotsTxtAndCheckAllowed,
  parseSibiBookRecord,
  searchPhysicalBooksFuzzy,
  validateDoublePasswordInput,
  type DigitalBook,
  type ExtractedBookMetadata,
  type LibraryUser,
  type LoanRecord,
  type PhysicalBook,
  type ReservationRecord,
  type TtsSectionStyleKey,
} from './src/lib/libraryLogic';
import { parseSibiDummyDataset } from './src/lib/sibiDummyScrape';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);

function resolveServerPort(): number {
  const argv = process.argv.slice(2);
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i];
    if (arg === '--port' && argv[i + 1]) {
      const parsed = Number(argv[i + 1]);
      if (Number.isInteger(parsed) && parsed > 0) return parsed;
    } else if (arg.startsWith('--port=')) {
      const parsed = Number(arg.slice('--port='.length));
      if (Number.isInteger(parsed) && parsed > 0) return parsed;
    }
  }
  const envPort = process.env.PORT?.trim();
  const nginxPort = process.env.NGINX_PORT?.trim();
  if (envPort && envPort !== nginxPort) {
    const parsed = Number(envPort);
    if (Number.isInteger(parsed) && parsed > 0) return parsed;
  }
  const defaultPort = Number(process.env.DEFAULT_APP_PORT || 3000);
  return Number.isInteger(defaultPort) && defaultPort > 0 ? defaultPort : 3000;
}

const PORT = resolveServerPort();
const TODAY_ISO = new Date().toISOString().slice(0, 10);
const JWT_SECRET = process.env.JWT_SECRET?.trim() || crypto.randomBytes(32).toString('hex');
const ENV_ADMIN_PASSCODE = process.env.ADMIN_PASSCODE?.trim() || '';
const ENV_ADMIN_USERNAME = process.env.ADMIN_USERNAME?.trim() || '';
const ENV_ADMIN_PASSWORD = process.env.ADMIN_PASSWORD?.trim() || '';
const GEMINI_API_KEY = process.env.GEMINI_API_KEY?.trim() || '';

// speechMetadata and speechConfig require v1beta (@google/genai >= 3.0.0 defaults to v1).
const ttsAi =
  GEMINI_API_KEY && GEMINI_API_KEY !== 'MY_GEMINI_API_KEY'
    ? new GoogleGenAI({
        apiKey: GEMINI_API_KEY,
        apiVersion: 'v1beta',
        httpOptions: {
          headers: {
            'User-Agent': 'aistudio-build',
          },
        },
      })
    : null;

interface CachedTtsEntry {
  audioBase64: string;
  mimeType: 'audio/wav';
  styleKey: TtsSectionStyleKey;
  stylePrompt: string;
  annotatedText: string;
  language: 'id' | 'en';
}

const ttsAudioCache = new Map<string, CachedTtsEntry>();
const TTS_ALLOWED_VOICES = new Set(['Puck', 'Charon', 'Kore', 'Fenrir', 'Zephyr']);

export type StaffRole = 'admin' | 'librarian';

interface StaffAccount {
  id: string;
  username: string;
  fullName: string;
  email: string;
  role: StaffRole;
  isSuperAdmin: boolean;
  salt: string;
  passwordHash: string;
  createdAt: string;
}

interface StaffTokenPayload {
  sub: string;
  fullName: string;
  email: string;
  role: StaffRole;
  exp: number;
}

interface AuthenticatedRequest extends Request {
  staffUser?: StaffTokenPayload;
}

const staffAccounts: StaffAccount[] = [];

function hashPasswordScrypt(password: string, salt?: string): { salt: string; hash: string } {
  const actualSalt = salt || crypto.randomBytes(16).toString('hex');
  const derived = crypto.scryptSync(password, actualSalt, 64).toString('hex');
  return { salt: actualSalt, hash: derived };
}

function verifyPasswordScrypt(password: string, salt: string, storedHashHex: string): boolean {
  const derived = crypto.scryptSync(password, salt, 64);
  const expected = Buffer.from(storedHashHex, 'hex');
  if (derived.length !== expected.length) return false;
  return crypto.timingSafeEqual(derived, expected);
}

function safeEqualStrings(a: string, b: string): boolean {
  const ha = crypto.createHash('sha256').update(a).digest();
  const hb = crypto.createHash('sha256').update(b).digest();
  return crypto.timingSafeEqual(ha, hb);
}

function base64UrlEncode(input: Buffer | string): string {
  return Buffer.from(input)
    .toString('base64')
    .replace(/=/g, '')
    .replace(/\+/g, '-')
    .replace(/\//g, '_');
}

function base64UrlDecode(input: string): string {
  const padded = input.replace(/-/g, '+').replace(/_/g, '/');
  const padLen = (4 - (padded.length % 4)) % 4;
  return Buffer.from(padded + '='.repeat(padLen), 'base64').toString('utf8');
}

function signStaffJwt(user: { id: string; fullName: string; email: string; role: StaffRole }): string {
  const header = base64UrlEncode(JSON.stringify({ alg: 'HS256', typ: 'JWT' }));
  const payload: StaffTokenPayload = {
    sub: user.id,
    fullName: user.fullName,
    email: user.email,
    role: user.role,
    exp: Math.floor(Date.now() / 1000) + 12 * 60 * 60,
  };
  const encodedPayload = base64UrlEncode(JSON.stringify(payload));
  const signature = base64UrlEncode(
    crypto.createHmac('sha256', JWT_SECRET).update(`${header}.${encodedPayload}`).digest(),
  );
  return `${header}.${encodedPayload}.${signature}`;
}

function verifyStaffJwt(token: string): StaffTokenPayload | null {
  const parts = token.split('.');
  if (parts.length !== 3) return null;
  const [header, payloadPart, signature] = parts;
  const expectedSig = base64UrlEncode(
    crypto.createHmac('sha256', JWT_SECRET).update(`${header}.${payloadPart}`).digest(),
  );
  if (!safeEqualStrings(signature, expectedSig)) return null;
  try {
    const parsed = JSON.parse(base64UrlDecode(payloadPart)) as StaffTokenPayload;
    if (!parsed || typeof parsed.exp !== 'number' || parsed.exp * 1000 < Date.now()) {
      return null;
    }
    if (parsed.role !== 'admin' && parsed.role !== 'librarian') {
      return null;
    }
    return parsed;
  } catch {
    return null;
  }
}

function requireStaffRoleMiddleware(allowedRoles: StaffRole[]) {
  return (req: AuthenticatedRequest, res: Response, next: NextFunction) => {
    const authHeader = req.header('authorization') || '';
    const match = authHeader.match(/^Bearer\s+(.+)$/i);
    if (!match) {
      res.status(401).json({ error: 'Autentikasi staf diperlukan. Silakan masuk terlebih dahulu.' });
      return;
    }
    const payload = verifyStaffJwt(match[1].trim());
    if (!payload) {
      res.status(401).json({ error: 'Sesi login tidak valid atau telah kedaluwarsa.' });
      return;
    }
    if (!allowedRoles.includes(payload.role)) {
      res.status(403).json({
        error: `Akses ditolak. Fitur ini memerlukan peran ${allowedRoles.join(' atau ')}.`,
      });
      return;
    }
    req.staffUser = payload;
    next();
  };
}

interface ApiKeyEntry {
  id: string;
  label: string;
  institutionCode: string;
  keyHash: string;
  previewKey: string;
  isRevoked: boolean;
  lastUsedAt: string | null;
}

interface ActivityLogEntry {
  id: string;
  actorId: string;
  action: string;
  detail: string;
  createdAt: string;
}

function hashApiKey(key: string): string {
  return crypto.createHash('sha256').update(key).digest('hex');
}

// Zero Dummy Data: clean database state on initial startup
const apiKeys: ApiKeyEntry[] = [];
const digitalBooks: DigitalBook[] = [];
const physicalBooks: PhysicalBook[] = [];
const users: LibraryUser[] = [];
const loans: LoanRecord[] = [];
const reservations: ReservationRecord[] = [];
const activityLogs: ActivityLogEntry[] = [];

function bootstrapSuperAdminIfEmpty(): void {
  if (staffAccounts.length > 0) return;
  if (!ENV_ADMIN_USERNAME || !ENV_ADMIN_PASSWORD) return;
  const cleanUser = ENV_ADMIN_USERNAME.toLowerCase();
  const { salt, hash } = hashPasswordScrypt(ENV_ADMIN_PASSWORD);
  staffAccounts.push({
    id: 'staff-superadmin',
    username: cleanUser,
    fullName: 'Super Admin',
    email: cleanUser.includes('@') ? cleanUser : `${cleanUser}@pustaka.local`,
    role: 'admin',
    isSuperAdmin: true,
    salt,
    passwordHash: hash,
    createdAt: new Date().toISOString(),
  });
}

bootstrapSuperAdminIfEmpty();

function recomputeLoanStatus(loan: LoanRecord): LoanRecord {
  if (loan.returnedAt) {
    return { ...loan, status: 'returned' };
  }
  const overdue = isLoanOverdue(loan.dueDate, TODAY_ISO, loan.returnedAt);
  return {
    ...loan,
    status: overdue ? 'overdue' : 'active',
  };
}

function requireApiKeyMiddleware(req: Request, res: Response, next: NextFunction) {
  const rawKey = req.header('X-API-Key');
  if (!rawKey) {
    res.status(401).json({ error: 'Header X-API-Key wajib disertakan.' });
    return;
  }
  const hashed = hashApiKey(rawKey);
  const found = apiKeys.find((k) => k.keyHash === hashed && !k.isRevoked);
  if (!found) {
    res.status(401).json({ error: 'API Key tidak valid atau telah dicabut.' });
    return;
  }
  found.lastUsedAt = new Date().toISOString();
  next();
}

const ACCENT_PALETTE = ['#0F766E', '#1E3A5F', '#7C4A21', '#7A2E3B', '#2F4858', '#8B4513'];
const SIBI_API_ORIGIN = 'https://api.buku.cloudapp.web.id';

async function assertSafePublicUrl(rawUrl: string): Promise<URL> {
  if (!isSafePublicHttpUrlSyntax(rawUrl)) {
    throw new Error('URL tidak diizinkan atau menggunakan alamat internal/privat.');
  }
  const parsed = new URL(rawUrl.trim());
  const host = parsed.hostname.toLowerCase().replace(/^\[|\]$/g, '');
  if (!/^[0-9.]+$/.test(host) && !host.includes(':')) {
    const records = await dns.lookup(host, { all: true });
    if (!records.length || records.some((r) => isPrivateOrReservedIp(r.address))) {
      throw new Error('Resolusi DNS URL mengarah ke alamat internal yang dilarang.');
    }
  }
  return parsed;
}

async function safeFetch(
  rawUrl: string,
  init: RequestInit = {},
  timeoutMs = 8000,
  maxRedirects = 3,
): Promise<globalThis.Response> {
  let currentUrl = rawUrl;
  for (let hop = 0; hop <= maxRedirects; hop++) {
    const validated = await assertSafePublicUrl(currentUrl);
    const controller = new AbortController();
    const timer = setTimeout(() => controller.abort(), timeoutMs);
    try {
      const response = await fetch(validated.toString(), {
        ...init,
        redirect: 'manual',
        signal: controller.signal,
        headers: {
          'User-Agent': 'PustakaTerpaduBot/1.0 (+https://pustaka.local)',
          ...(init.headers || {}),
        },
      });
      if (response.status >= 300 && response.status < 400) {
        const location = response.headers.get('location');
        if (!location || hop === maxRedirects) {
          throw new Error('Terlalu banyak pengalihan URL.');
        }
        currentUrl = new URL(location, validated).toString();
        continue;
      }
      return response;
    } finally {
      clearTimeout(timer);
    }
  }
  throw new Error('Gagal mengambil sumber eksternal.');
}

function makeBookRecord(
  meta: ExtractedBookMetadata,
  sourceUrl: string,
  indexSeed: number,
): DigitalBook {
  const accentColor = ACCENT_PALETTE[indexSeed % ACCENT_PALETTE.length];
  const pages =
    meta.pages && meta.pages.length > 0
      ? meta.pages
      : [
          `${meta.title}. Oleh ${meta.author}. ${meta.synopsis}`,
          `Arsip Terindeks dari ${sourceUrl}.${meta.pdfUrl ? ` Dokumen PDF tersedia: ${meta.pdfUrl}` : ''} Siap dibaca pada Flipbook Kanvas 2D dan modul Text-to-Speech.`,
        ];

  const detectedLanguage =
    meta.language || detectLanguageFromText(`${meta.title} ${meta.synopsis} ${pages.join(' ')}`);

  return {
    id: `bk-${Date.now().toString().slice(-5)}-${indexSeed}`,
    title: meta.title,
    author: meta.author,
    genre: meta.genre || mapSubjectToGenre(meta.title),
    isbn: meta.isbn || `978-602-${Math.floor(1000 + Math.random() * 8999)}-0`,
    synopsis: meta.synopsis,
    coverUrl: meta.coverUrl,
    accentColor,
    rating: 4.8,
    publishedYear: meta.publishedYear || 2025,
    totalPages: pages.length,
    sourceUrl,
    pdfUrl: meta.pdfUrl || null,
    publisher: meta.publisher,
    language: detectedLanguage,
    lastCheckedAt: null,
    isLinkValid: null,
    lastHttpStatus: null,
    pages,
  };
}

async function checkBookLinkHealth(book: DigitalBook): Promise<DigitalBook> {
  const targetUrl = book.pdfUrl || book.sourceUrl;
  const checkedAt = new Date().toISOString();
  if (!targetUrl || !isSafePublicHttpUrlSyntax(targetUrl)) {
    book.isLinkValid = false;
    book.lastHttpStatus = 404;
    book.lastCheckedAt = checkedAt;
    return book;
  }
  try {
    let response = await safeFetch(targetUrl, { method: 'HEAD' }, 7000);
    if (response.status === 405 || response.status === 501) {
      response = await safeFetch(
        targetUrl,
        { method: 'GET', headers: { Range: 'bytes=0-0' } },
        7000,
      );
    }
    book.isLinkValid = response.status >= 200 && response.status < 400;
    book.lastHttpStatus = response.status;
    book.lastCheckedAt = checkedAt;
  } catch {
    book.isLinkValid = false;
    book.lastHttpStatus = 500;
    book.lastCheckedAt = checkedAt;
  }
  return book;
}

function findDuplicateBook(candidate: { sourceUrl: string; pdfUrl?: string | null; title: string }): DigitalBook | undefined {
  const normSource = candidate.sourceUrl.replace(/\/+$/, '').toLowerCase();
  const normPdf = candidate.pdfUrl ? candidate.pdfUrl.trim().toLowerCase() : '';
  const normTitle = candidate.title.trim().toLowerCase();
  return digitalBooks.find((existing) => {
    if (existing.sourceUrl && existing.sourceUrl.replace(/\/+$/, '').toLowerCase() === normSource) {
      return true;
    }
    if (normPdf && existing.pdfUrl && existing.pdfUrl.trim().toLowerCase() === normPdf) {
      return true;
    }
    return existing.title.trim().toLowerCase() === normTitle;
  });
}

function addBookIfNew(book: DigitalBook): { added: boolean; book: DigitalBook } {
  const dup = findDuplicateBook({
    sourceUrl: book.sourceUrl || '',
    pdfUrl: book.pdfUrl,
    title: book.title,
  });
  if (dup) {
    if (!dup.pdfUrl && book.pdfUrl) dup.pdfUrl = book.pdfUrl;
    if (!dup.coverUrl && book.coverUrl) dup.coverUrl = book.coverUrl;
    if (!dup.language && book.language) dup.language = book.language;
    return { added: false, book: dup };
  }
  digitalBooks.unshift(book);
  return { added: true, book };
}

async function fetchSibiJson(endpointPath: string): Promise<unknown> {
  const res = await safeFetch(`${SIBI_API_ORIGIN}${endpointPath}`, {
    headers: { Accept: 'application/json' },
  }, 9000);
  if (!res.ok) {
    throw new Error(`API SIBI merespons status ${res.status}`);
  }
  return res.json();
}

const ROBOTS_BOT_AGENT = 'PustakaTerpaduBot';
const robotsCache = new Map<string, string>();

async function isAllowedByRobotsTxt(targetUrl: string): Promise<boolean> {
  try {
    const parsed = new URL(targetUrl);
    const origin = parsed.origin;
    let robotsText = robotsCache.get(origin);
    if (robotsText === undefined) {
      try {
        const res = await safeFetch(`${origin}/robots.txt`, {
          headers: { Accept: 'text/plain,*/*' },
        }, 5000);
        robotsText = res.ok ? await res.text() : '';
      } catch {
        robotsText = '';
      }
      if (robotsCache.size >= 64) robotsCache.clear();
      robotsCache.set(origin, robotsText);
    }
    return parseRobotsTxtAndCheckAllowed(robotsText, targetUrl, ROBOTS_BOT_AGENT);
  } catch {
    return false;
  }
}

function sleepDownloadDelay(): Promise<void> {
  const delayMs = 1000 + crypto.randomInt(1501); // 1000ms - 2500ms ethical crawl delay
  return new Promise((resolve) => setTimeout(resolve, delayMs));
}

async function startServer() {
  const app = express();
  app.use(express.json({ limit: '1mb' }));

  // Auth & RBAC routes
  app.get('/api/auth/status', (_req, res) => {
    res.json({
      needsInitialSetup: !ENV_ADMIN_PASSCODE && staffAccounts.length === 0,
      envAdminConfigured: Boolean(
        ENV_ADMIN_PASSCODE || (ENV_ADMIN_USERNAME && ENV_ADMIN_PASSWORD),
      ),
    });
  });

  app.post('/api/auth/setup', (req, res) => {
    if (ENV_ADMIN_PASSCODE || staffAccounts.length > 0) {
      res.status(403).json({
        error: 'Akun Super Admin awal sudah dikonfigurasi. Gunakan formulir login.',
      });
      return;
    }
    const { fullName, email, password, role } = req.body as {
      fullName?: string;
      email?: string;
      password?: string;
      role?: string;
    };
    const cleanEmail = (email || '').trim().toLowerCase();
    const cleanName = (fullName || '').trim();
    if (!cleanName || !cleanEmail || !password || password.length < 6) {
      res.status(400).json({
        error: 'Nama lengkap, email/username valid, dan kata sandi minimal 6 karakter wajib diisi.',
      });
      return;
    }
    const assignedRole: StaffRole = role === 'librarian' ? 'librarian' : 'admin';
    const { salt, hash } = hashPasswordScrypt(password);
    const created: StaffAccount = {
      id: `staff-${Date.now().toString().slice(-5)}`,
      username: cleanEmail.split('@')[0] || cleanEmail,
      fullName: cleanName,
      email: cleanEmail.includes('@') ? cleanEmail : `${cleanEmail}@pustaka.local`,
      role: assignedRole,
      isSuperAdmin: assignedRole === 'admin',
      salt,
      passwordHash: hash,
      createdAt: new Date().toISOString(),
    };
    staffAccounts.push(created);
    const token = signStaffJwt(created);
    res.status(201).json({
      token,
      user: {
        id: created.id,
        fullName: created.fullName,
        email: created.email,
        role: created.role,
      },
    });
  });

  app.post('/api/auth/login', (req, res) => {
    const { email, username, password, roleHint } = req.body as {
      email?: string;
      username?: string;
      password?: string;
      roleHint?: string;
    };
    const identifier = (email || username || '').trim().toLowerCase();
    const rawPass = password || '';
    if (!identifier || !rawPass) {
      res.status(400).json({ error: 'Username/email dan kata sandi wajib diisi.' });
      return;
    }

    if (ENV_ADMIN_PASSCODE && safeEqualStrings(rawPass, ENV_ADMIN_PASSCODE)) {
      const assignedRole: StaffRole = roleHint === 'librarian' ? 'librarian' : 'admin';
      const user = {
        id: `staff-env-${assignedRole}`,
        fullName: assignedRole === 'admin' ? 'Super Admin' : 'Pustakawan Sirkulasi',
        email: identifier.includes('@') ? identifier : `${identifier}@pustaka.local`,
        role: assignedRole,
      };
      const token = signStaffJwt(user);
      res.json({ token, user });
      return;
    }

    const found = staffAccounts.find(
      (acc) => acc.email === identifier || acc.username === identifier,
    );
    if (!found || !verifyPasswordScrypt(rawPass, found.salt, found.passwordHash)) {
      res.status(401).json({ error: 'Username/email atau kata sandi staf tidak valid.' });
      return;
    }

    const token = signStaffJwt(found);
    res.json({
      token,
      user: {
        id: found.id,
        fullName: found.fullName,
        email: found.email,
        role: found.role,
      },
    });
  });

  app.get('/api/auth/me', requireStaffRoleMiddleware(['admin', 'librarian']), (req: AuthenticatedRequest, res) => {
    res.json({ user: req.staffUser });
  });

  app.post('/api/admin/staff', requireStaffRoleMiddleware(['admin']), (req, res) => {
    const { fullName, email, password, role } = req.body as {
      fullName?: string;
      email?: string;
      password?: string;
      role?: string;
    };
    const cleanEmail = (email || '').trim().toLowerCase();
    const cleanName = (fullName || '').trim();
    if (!cleanName || !cleanEmail || !password || password.length < 6) {
      res.status(400).json({ error: 'Nama, email, dan kata sandi minimal 6 karakter wajib diisi.' });
      return;
    }
    if (staffAccounts.some((acc) => acc.email === cleanEmail)) {
      res.status(409).json({ error: 'Email staf sudah terdaftar.' });
      return;
    }
    const assignedRole: StaffRole = role === 'admin' ? 'admin' : 'librarian';
    const { salt, hash } = hashPasswordScrypt(password);
    const created: StaffAccount = {
      id: `staff-${Date.now().toString().slice(-5)}`,
      username: cleanEmail.split('@')[0] || cleanEmail,
      fullName: cleanName,
      email: cleanEmail,
      role: assignedRole,
      isSuperAdmin: false,
      salt,
      passwordHash: hash,
      createdAt: new Date().toISOString(),
    };
    staffAccounts.push(created);
    res.status(201).json({
      id: created.id,
      fullName: created.fullName,
      email: created.email,
      role: created.role,
    });
  });

  // Double-Password Verified System Reset (TRUNCATE operational tables, preserve Super Admin only)
  app.post(
    '/api/admin/reset-system',
    requireStaffRoleMiddleware(['admin']),
    (req: AuthenticatedRequest, res) => {
      const { currentPassword, confirmPassword } = req.body as {
        currentPassword?: string;
        confirmPassword?: string;
      };
      const doubleCheck = validateDoublePasswordInput(
        currentPassword || '',
        confirmPassword || '',
      );
      if (!doubleCheck.valid) {
        res.status(400).json({ error: doubleCheck.error });
        return;
      }

      const rawPassword = (currentPassword || '').trim();
      const actorId = req.staffUser?.sub || '';
      let passwordValid = false;

      if (ENV_ADMIN_PASSCODE && safeEqualStrings(rawPassword, ENV_ADMIN_PASSCODE)) {
        passwordValid = true;
      } else {
        const account =
          staffAccounts.find((a) => a.id === actorId) ||
          staffAccounts.find((a) => a.isSuperAdmin && a.role === 'admin');
        if (account && verifyPasswordScrypt(rawPassword, account.salt, account.passwordHash)) {
          passwordValid = true;
        }
      }

      if (!passwordValid) {
        res.status(401).json({ error: 'Password Admin tidak valid. Reset sistem dibatalkan.' });
        return;
      }

      // Truncate all operational/transactional collections cleanly, keeping only Super Admin
      digitalBooks.length = 0;
      physicalBooks.length = 0;
      loans.length = 0;
      reservations.length = 0;
      users.length = 0;
      apiKeys.length = 0;
      activityLogs.length = 0;
      ttsAudioCache.clear();

      const keptSuperAdmin =
        staffAccounts.find((a) => a.isSuperAdmin) ||
        staffAccounts.find((a) => a.id === actorId && a.role === 'admin') ||
        null;
      staffAccounts.length = 0;
      if (keptSuperAdmin) {
        keptSuperAdmin.isSuperAdmin = true;
        staffAccounts.push(keptSuperAdmin);
      }

      activityLogs.push({
        id: `log-${Date.now()}`,
        actorId: keptSuperAdmin?.id || actorId || 'superadmin',
        action: 'system_reset',
        detail: 'Seluruh tabel transaksi & katalog dikosongkan; hanya akun Super Admin dipertahankan.',
        createdAt: new Date().toISOString(),
      });

      res.json({
        ok: true,
        message: 'Seluruh data katalog, peminjaman, reservasi, dan log berhasil direset. Akun Super Admin tetap aman.',
      });
    },
  );

  app.get('/api/books/digital', (req, res) => {
    const genre = typeof req.query.genre === 'string' ? req.query.genre : 'Semua';
    const language = typeof req.query.language === 'string' ? req.query.language : 'Semua';
    const letter = typeof req.query.letter === 'string' ? req.query.letter : '';
    const query = typeof req.query.q === 'string' ? req.query.q : '';
    const sort =
      req.query.sort === 'featured' ||
      req.query.sort === 'za' ||
      req.query.sort === 'year'
        ? req.query.sort
        : 'az';
    const page = Number(req.query.page || 1);
    const perPage = Number(req.query.per_page || 10);

    const result = filterAndSortDigitalBooks(digitalBooks, {
      genre,
      language,
      letter,
      query,
      sort,
      page,
      perPage,
    });
    res.json(result);
  });

  app.get('/api/books/digital/:id', (req, res) => {
    const book = digitalBooks.find((b) => b.id === req.params.id);
    if (!book) {
      res.status(404).json({ error: 'Buku digital tidak ditemukan.' });
      return;
    }
    res.json(book);
  });

  app.get('/api/books/digital/:id/pdf', async (req, res) => {
    const book = digitalBooks.find((b) => b.id === req.params.id);
    if (!book || !book.pdfUrl) {
      res.status(404).json({ error: 'Berkas PDF untuk buku ini tidak tersedia.' });
      return;
    }

    try {
      const headers: Record<string, string> = { Accept: 'application/pdf,*/*' };
      const rawRange = req.header('range');
      if (rawRange && /^bytes=\d+-\d*$/i.test(rawRange.trim())) {
        headers.Range = rawRange.trim();
      }

      const upstream = await safeFetch(book.pdfUrl, { headers }, 20000);
      if (!upstream.ok && upstream.status !== 206) {
        res.status(502).json({ error: `Gagal mengunduh PDF sumber (${upstream.status}).` });
        return;
      }

      const contentType = (upstream.headers.get('content-type') || '').toLowerCase();
      if (
        contentType &&
        !contentType.includes('pdf') &&
        !contentType.includes('octet-stream')
      ) {
        res.status(415).json({ error: 'Tautan sumber tidak mengembalikan dokumen PDF yang valid.' });
        return;
      }

      const contentLength = Number(upstream.headers.get('content-length') || '0');
      if (contentLength > 60 * 1024 * 1024) {
        res.status(413).json({ error: 'Ukuran berkas PDF melebihi batas 60 MB.' });
        return;
      }

      res.status(upstream.status);
      res.setHeader('Content-Type', 'application/pdf');
      res.setHeader('X-Content-Type-Options', 'nosniff');
      res.setHeader('Cache-Control', 'public, max-age=3600');
      const acceptRanges = upstream.headers.get('accept-ranges');
      if (acceptRanges) res.setHeader('Accept-Ranges', acceptRanges);
      const contentRange = upstream.headers.get('content-range');
      if (contentRange) res.setHeader('Content-Range', contentRange);
      if (contentLength > 0) res.setHeader('Content-Length', String(contentLength));

      if (!upstream.body) {
        res.end();
        return;
      }

      const MAX_PDF_BYTES = 60 * 1024 * 1024;
      let streamedBytes = 0;
      const sourceStream = Readable.fromWeb(
        upstream.body as unknown as import('node:stream/web').ReadableStream,
      );
      sourceStream.on('data', (chunk: Buffer) => {
        streamedBytes += chunk.length;
        if (streamedBytes > MAX_PDF_BYTES) {
          sourceStream.destroy(new Error('Ukuran berkas PDF melebihi batas 60 MB.'));
        }
      });
      sourceStream.on('error', () => {
        if (!res.headersSent) {
          res.status(413).json({ error: 'Ukuran berkas PDF melebihi batas 60 MB.' });
        } else {
          res.destroy();
        }
      });
      res.on('close', () => {
        if (!sourceStream.destroyed) sourceStream.destroy();
      });
      sourceStream.pipe(res);
    } catch {
      if (!res.headersSent) {
        res.status(502).json({ error: 'Gagal mengalirkan berkas PDF eksternal.' });
      }
    }
  });

  app.get('/api/books/physical', (_req, res) => {
    res.json(physicalBooks);
  });

  app.post('/api/books/physical', requireStaffRoleMiddleware(['admin', 'librarian']), (req, res) => {
    const { title, author, genre, isbn, shelfCode, totalCopies } = req.body as Partial<PhysicalBook>;
    const cleanTitle = (title || '').trim();
    const cleanAuthor = (author || '').trim();
    if (!cleanTitle || !cleanAuthor) {
      res.status(400).json({ error: 'Judul dan penulis buku fisik wajib diisi.' });
      return;
    }
    const copies = Math.max(1, Number(totalCopies) || 3);
    const created: PhysicalBook = {
      id: `phy-${Date.now().toString().slice(-6)}`,
      title: cleanTitle,
      author: cleanAuthor,
      genre: (genre || mapSubjectToGenre(cleanTitle)).trim(),
      isbn: (isbn || '-').trim(),
      shelfCode: (shelfCode || 'RAK-UMUM').trim().toUpperCase(),
      totalCopies: copies,
      availableCopies: copies,
    };
    physicalBooks.unshift(created);
    res.status(201).json(created);
  });

  app.put('/api/books/physical/:id', requireStaffRoleMiddleware(['admin', 'librarian']), (req, res) => {
    const idx = physicalBooks.findIndex((b) => b.id === req.params.id);
    if (idx === -1) {
      res.status(404).json({ error: 'Buku fisik tidak ditemukan.' });
      return;
    }
    const existing = physicalBooks[idx];
    const { title, author, genre, isbn, shelfCode, totalCopies, availableCopies } = req.body as Partial<PhysicalBook>;
    const newTotal = totalCopies !== undefined ? Math.max(1, Number(totalCopies)) : existing.totalCopies;
    const newAvail =
      availableCopies !== undefined
        ? Math.max(0, Math.min(newTotal, Number(availableCopies)))
        : Math.min(existing.availableCopies, newTotal);

    physicalBooks[idx] = {
      ...existing,
      title: title !== undefined ? title.trim() : existing.title,
      author: author !== undefined ? author.trim() : existing.author,
      genre: genre !== undefined ? genre.trim() : existing.genre,
      isbn: isbn !== undefined ? isbn.trim() : existing.isbn,
      shelfCode: shelfCode !== undefined ? shelfCode.trim().toUpperCase() : existing.shelfCode,
      totalCopies: newTotal,
      availableCopies: newAvail,
    };
    res.json(physicalBooks[idx]);
  });

  app.delete('/api/books/physical/:id', requireStaffRoleMiddleware(['admin']), (req, res) => {
    const hasActiveLoan = loans.some((l) => l.bookPhysicalId === req.params.id && !l.returnedAt);
    if (hasActiveLoan) {
      res.status(409).json({ error: 'Buku fisik sedang dalam peminjaman aktif dan tidak dapat dihapus.' });
      return;
    }
    const idx = physicalBooks.findIndex((b) => b.id === req.params.id);
    if (idx === -1) {
      res.status(404).json({ error: 'Buku fisik tidak ditemukan.' });
      return;
    }
    const [removed] = physicalBooks.splice(idx, 1);
    res.json({ deletedId: removed.id });
  });

  app.get('/api/books/physical/search', (req, res) => {
    const q = typeof req.query.q === 'string' ? req.query.q : '';
    res.json(searchPhysicalBooksFuzzy(physicalBooks, q));
  });

  app.get('/api/users', requireStaffRoleMiddleware(['admin', 'librarian']), (_req, res) => {
    res.json(users);
  });

  app.post('/api/users', requireStaffRoleMiddleware(['admin', 'librarian']), (req, res) => {
    const { fullName, email, externalLmsId, role } = req.body as Partial<LibraryUser>;
    const cleanName = (fullName || '').trim();
    const cleanEmail = (email || '').trim().toLowerCase();
    if (!cleanName || !cleanEmail || !cleanEmail.includes('@')) {
      res.status(400).json({ error: 'Nama lengkap dan email valid wajib diisi.' });
      return;
    }
    if (users.some((u) => u.email.toLowerCase() === cleanEmail)) {
      res.status(409).json({ error: 'Email anggota sudah terdaftar.' });
      return;
    }
    const assignedRole = role === 'admin' || role === 'librarian' ? role : 'member';
    const created: LibraryUser = {
      id: `usr-${Date.now().toString().slice(-4)}-${users.length + 1}`,
      externalLmsId: (externalLmsId || `NIS-${Math.floor(10000 + Math.random() * 89999)}`).trim(),
      fullName: cleanName,
      email: cleanEmail,
      role: assignedRole,
    };
    users.unshift(created);
    res.status(201).json(created);
  });

  app.delete('/api/users/:id', requireStaffRoleMiddleware(['admin']), (req, res) => {
    const hasActiveLoan = loans.some((l) => l.userId === req.params.id && !l.returnedAt);
    if (hasActiveLoan) {
      res.status(409).json({ error: 'Anggota memiliki pinjaman buku yang belum dikembalikan.' });
      return;
    }
    const idx = users.findIndex((u) => u.id === req.params.id);
    if (idx === -1) {
      res.status(404).json({ error: 'Data anggota tidak ditemukan.' });
      return;
    }
    const [removed] = users.splice(idx, 1);
    res.json({ deletedId: removed.id });
  });

  app.get('/api/loans', (_req, res) => {
    const enriched = loans.map(recomputeLoanStatus);
    res.json(enriched);
  });

  app.post('/api/loans', requireStaffRoleMiddleware(['admin', 'librarian']), (req, res) => {
    const { userId, bookPhysicalId, manualTitle, manualIsbn, manualAuthor, durationDays } = req.body as {
      userId?: string;
      bookPhysicalId?: string;
      manualTitle?: string;
      manualIsbn?: string;
      manualAuthor?: string;
      durationDays?: number;
    };

    if (!userId) {
      res.status(400).json({ error: 'Anggota perpustakaan wajib dipilih.' });
      return;
    }

    const user = users.find((u) => u.id === userId);
    if (!user) {
      res.status(404).json({ error: 'Data anggota tidak ditemukan.' });
      return;
    }

    let book: PhysicalBook | undefined;
    let autoIndexedBook: PhysicalBook | null = null;

    if (bookPhysicalId) {
      book = physicalBooks.find((b) => b.id === bookPhysicalId);
    }

    const cleanTitle = (manualTitle || '').trim();
    const cleanIsbn = (manualIsbn || '').trim();
    const cleanAuthor = (manualAuthor || '').trim();

    if (!book && (cleanTitle || cleanIsbn)) {
      const normIncomingTitle = normalizeSearchText(cleanTitle);
      book = physicalBooks.find((existing) => {
        if (cleanIsbn && existing.isbn && existing.isbn !== '-' && existing.isbn.toLowerCase() === cleanIsbn.toLowerCase()) {
          return true;
        }
        return Boolean(normIncomingTitle) && normalizeSearchText(existing.title) === normIncomingTitle;
      });

      if (!book) {
        const createdTitle = cleanTitle || `Koleksi ISBN ${cleanIsbn}`;
        book = {
          id: `phy-${Date.now().toString().slice(-6)}`,
          title: createdTitle,
          author: cleanAuthor || 'Terindeks Otomatis',
          genre: mapSubjectToGenre(createdTitle),
          isbn: cleanIsbn || '-',
          shelfCode: 'AUTO-IDX',
          totalCopies: 3,
          availableCopies: 3,
        };
        physicalBooks.unshift(book);
        autoIndexedBook = book;
      }
    }

    if (!book) {
      res.status(400).json({ error: 'Masukkan judul buku fisik atau ISBN untuk mencatat peminjaman.' });
      return;
    }
    if (book.availableCopies <= 0) {
      res.status(409).json({ error: 'Stok buku fisik sedang habis. Silakan buat reservasi.' });
      return;
    }

    const safeDays = Math.min(30, Math.max(1, Number(durationDays || 7)));
    const now = new Date();
    const due = new Date(now.getTime() + safeDays * 24 * 60 * 60 * 1000);

    book.availableCopies -= 1;
    const created: LoanRecord = {
      id: `loan-${Date.now().toString().slice(-6)}`,
      userId: user.id,
      userName: user.fullName,
      bookPhysicalId: book.id,
      bookTitle: book.title,
      borrowedAt: now.toISOString().slice(0, 10),
      dueDate: due.toISOString().slice(0, 10),
      returnedAt: null,
      status: 'active',
    };
    loans.unshift(created);
    res.status(201).json({ ...created, autoIndexedBook });
  });

  app.post('/api/loans/:id/return', requireStaffRoleMiddleware(['admin', 'librarian']), (req, res) => {
    const idx = loans.findIndex((l) => l.id === req.params.id);
    if (idx === -1) {
      res.status(404).json({ error: 'Data peminjaman tidak ditemukan.' });
      return;
    }
    const existing = loans[idx];
    if (existing.returnedAt) {
      res.status(400).json({ error: 'Buku ini sudah dikembalikan sebelumnya.' });
      return;
    }

    const updated: LoanRecord = {
      ...existing,
      returnedAt: TODAY_ISO,
      status: 'returned',
    };
    loans[idx] = updated;

    const physical = physicalBooks.find((b) => b.id === existing.bookPhysicalId);
    if (physical && physical.availableCopies < physical.totalCopies) {
      physical.availableCopies += 1;
    }

    res.json(updated);
  });

  app.delete('/api/loans/:id', requireStaffRoleMiddleware(['admin', 'librarian']), (req, res) => {
    const idx = loans.findIndex((l) => l.id === req.params.id);
    if (idx === -1) {
      res.status(404).json({ error: 'Data peminjaman tidak ditemukan.' });
      return;
    }
    const [removed] = loans.splice(idx, 1);
    if (!removed.returnedAt) {
      const physical = physicalBooks.find((b) => b.id === removed.bookPhysicalId);
      if (physical && physical.availableCopies < physical.totalCopies) {
        physical.availableCopies += 1;
      }
    }
    res.json({ deletedId: removed.id });
  });

  app.get('/api/reservations', (_req, res) => {
    res.json(reservations);
  });

  app.post('/api/reservations', requireStaffRoleMiddleware(['admin', 'librarian']), (req, res) => {
    const { userId, bookPhysicalId } = req.body as {
      userId?: string;
      bookPhysicalId?: string;
    };
    if (!userId || !bookPhysicalId) {
      res.status(400).json({ error: 'Anggota dan buku fisik wajib dipilih untuk reservasi.' });
      return;
    }
    const user = users.find((u) => u.id === userId);
    const book = physicalBooks.find((b) => b.id === bookPhysicalId);
    if (!user || !book) {
      res.status(404).json({ error: 'Anggota atau buku tidak ditemukan.' });
      return;
    }
    const now = new Date();
    const expires = new Date(now.getTime() + 48 * 60 * 60 * 1000);
    const created: ReservationRecord = {
      id: `res-${Date.now().toString().slice(-6)}`,
      userId: user.id,
      userName: user.fullName,
      bookPhysicalId: book.id,
      bookTitle: book.title,
      reservedAt: now.toISOString(),
      expiresAt: expires.toISOString(),
      status: 'pending',
    };
    reservations.unshift(created);
    res.status(201).json(created);
  });

  app.patch('/api/reservations/:id', requireStaffRoleMiddleware(['admin', 'librarian']), (req, res) => {
    const idx = reservations.findIndex((r) => r.id === req.params.id);
    if (idx === -1) {
      res.status(404).json({ error: 'Reservasi tidak ditemukan.' });
      return;
    }
    const { status } = req.body as { status?: 'pending' | 'fulfilled' | 'cancelled' };
    if (status === 'pending' || status === 'fulfilled' || status === 'cancelled') {
      reservations[idx] = { ...reservations[idx], status };
    }
    res.json(reservations[idx]);
  });

  // Admin & Staff Overview Stats
  app.get('/api/admin/stats', requireStaffRoleMiddleware(['admin', 'librarian']), (_req, res) => {
    const enrichedLoans = loans.map(recomputeLoanStatus);
    const activeLoans = enrichedLoans.filter((l) => l.status === 'active').length;
    const overdueLoans = enrichedLoans.filter((l) => l.status === 'overdue').length;
    const returnedLoans = enrichedLoans.filter((l) => l.status === 'returned').length;
    const pendingReservations = reservations.filter((r) => r.status === 'pending').length;
    const validPdfLinks = digitalBooks.filter((b) => b.isLinkValid === true).length;
    const brokenPdfLinks = digitalBooks.filter((b) => b.isLinkValid === false).length;
    const uncheckedPdfLinks = digitalBooks.filter(
      (b) => b.isLinkValid === null || b.isLinkValid === undefined,
    ).length;
    const totalPhysicalStock = physicalBooks.reduce((sum, b) => sum + b.totalCopies, 0);
    const availablePhysicalStock = physicalBooks.reduce((sum, b) => sum + b.availableCopies, 0);

    res.json({
      totalDigitalBooks: digitalBooks.length,
      totalPhysicalBooks: physicalBooks.length,
      totalPhysicalStock,
      availablePhysicalStock,
      totalMembers: users.length,
      activeLoans,
      overdueLoans,
      returnedLoans,
      pendingReservations,
      validPdfLinks,
      brokenPdfLinks,
      uncheckedPdfLinks,
    });
  });

  // Admin digital catalog table + PDF Link Health Check
  app.get('/api/admin/books', requireStaffRoleMiddleware(['admin', 'librarian']), (_req, res) => {
    res.json(digitalBooks);
  });

  app.post('/api/admin/books', requireStaffRoleMiddleware(['admin', 'librarian']), (req, res) => {
    const {
      title,
      author,
      genre,
      isbn,
      synopsis,
      coverUrl,
      pdfUrl,
      publisher,
      language,
      publishedYear,
      pages,
    } = req.body as Partial<DigitalBook>;
    const cleanTitle = (title || '').trim();
    const cleanAuthor = (author || '').trim();
    if (!cleanTitle || !cleanAuthor) {
      res.status(400).json({ error: 'Judul dan nama penulis wajib diisi.' });
      return;
    }
    const cleanPdf = (pdfUrl || '').trim();
    if (cleanPdf && !isSafePublicHttpUrlSyntax(cleanPdf)) {
      res.status(400).json({ error: 'URL berkas PDF tidak valid atau menggunakan protokol yang dilarang.' });
      return;
    }
    const cleanCover = (coverUrl || '').trim();
    if (cleanCover && !isSafePublicHttpUrlSyntax(cleanCover)) {
      res.status(400).json({ error: 'URL gambar sampul tidak valid.' });
      return;
    }

    const generatedId = `bk-${Date.now().toString().slice(-5)}-${digitalBooks.length + 1}`;
    const accentColor = ACCENT_PALETTE[digitalBooks.length % ACCENT_PALETTE.length];
    const pageList =
      Array.isArray(pages) && pages.length > 0
        ? pages
        : [
            `${cleanTitle}. Karya ${cleanAuthor}. ${synopsis || 'Buku katalog digital Pustaka Literasi.'}`,
            `Dokumen terindeks. ${cleanPdf ? `Tautan PDF: ${cleanPdf}` : 'Buku dapat dibaca melalui pembaca digital.'}`,
          ];

    const detectedLanguage =
      language?.trim() || detectLanguageFromText(`${cleanTitle} ${synopsis || ''}`);

    const created: DigitalBook = {
      id: generatedId,
      title: cleanTitle,
      author: cleanAuthor,
      genre: (genre || mapSubjectToGenre(cleanTitle)).trim(),
      isbn: (isbn || `978-602-${Math.floor(1000 + Math.random() * 8999)}-0`).trim(),
      synopsis: (synopsis || 'Belum ada sinopsis.').trim(),
      coverUrl: cleanCover || null,
      accentColor,
      rating: 4.8,
      publishedYear: Number(publishedYear) || new Date().getFullYear(),
      totalPages: pageList.length,
      sourceUrl: cleanPdf || `https://pustaka.local/katalog/${generatedId}`,
      pdfUrl: cleanPdf || null,
      publisher: (publisher || 'Penerbit Pustaka').trim(),
      language: detectedLanguage,
      lastCheckedAt: null,
      isLinkValid: null,
      lastHttpStatus: null,
      pages: pageList,
    };

    const outcome = addBookIfNew(created);
    res.status(outcome.added ? 201 : 200).json(outcome.book);
  });

  app.put('/api/admin/books/:id', requireStaffRoleMiddleware(['admin', 'librarian']), (req, res) => {
    const idx = digitalBooks.findIndex((b) => b.id === req.params.id);
    if (idx === -1) {
      res.status(404).json({ error: 'Buku digital tidak ditemukan.' });
      return;
    }
    const {
      title,
      author,
      genre,
      isbn,
      synopsis,
      coverUrl,
      pdfUrl,
      publisher,
      language,
      publishedYear,
    } = req.body as Partial<DigitalBook>;
    const existing = digitalBooks[idx];
    const cleanTitle = title !== undefined ? title.trim() : existing.title;
    const cleanAuthor = author !== undefined ? author.trim() : existing.author;
    if (!cleanTitle || !cleanAuthor) {
      res.status(400).json({ error: 'Judul dan nama penulis tidak boleh kosong.' });
      return;
    }

    const cleanPdf =
      pdfUrl !== undefined && pdfUrl !== null ? pdfUrl.trim() : existing.pdfUrl || '';
    if (cleanPdf && !isSafePublicHttpUrlSyntax(cleanPdf)) {
      res.status(400).json({ error: 'URL berkas PDF tidak valid.' });
      return;
    }
    const cleanCover =
      coverUrl !== undefined && coverUrl !== null ? coverUrl.trim() : existing.coverUrl || '';
    if (cleanCover && !isSafePublicHttpUrlSyntax(cleanCover)) {
      res.status(400).json({ error: 'URL gambar sampul tidak valid.' });
      return;
    }

    digitalBooks[idx] = {
      ...existing,
      title: cleanTitle,
      author: cleanAuthor,
      genre: genre !== undefined ? genre.trim() : existing.genre,
      isbn: isbn !== undefined ? isbn.trim() : existing.isbn,
      synopsis: synopsis !== undefined ? synopsis.trim() : existing.synopsis,
      coverUrl: cleanCover || null,
      pdfUrl: cleanPdf || null,
      publisher: publisher !== undefined ? publisher.trim() : existing.publisher,
      language: language !== undefined ? language.trim() : existing.language,
      publishedYear: publishedYear !== undefined ? Number(publishedYear) : existing.publishedYear,
    };

    res.json(digitalBooks[idx]);
  });

  app.post(
    '/api/admin/books/:id/health-check',
    requireStaffRoleMiddleware(['admin', 'librarian']),
    async (req, res) => {
      const book = digitalBooks.find((b) => b.id === req.params.id);
      if (!book) {
        res.status(404).json({ error: 'Buku digital tidak ditemukan.' });
        return;
      }
      const updated = await checkBookLinkHealth(book);
      res.json(updated);
    },
  );

  app.post(
    '/api/admin/books/health-check',
    requireStaffRoleMiddleware(['admin', 'librarian']),
    async (_req, res) => {
      const targets = digitalBooks.filter((b) => Boolean(b.pdfUrl || b.sourceUrl)).slice(0, 20);
      for (let i = 0; i < targets.length; i += 4) {
        const batch = targets.slice(i, i + 4);
        await Promise.allSettled(batch.map((b) => checkBookLinkHealth(b)));
      }
      const validCount = targets.filter((b) => b.isLinkValid === true).length;
      const brokenCount = targets.filter((b) => b.isLinkValid === false).length;
      res.json({
        checkedCount: targets.length,
        validCount,
        brokenCount,
        books: digitalBooks,
      });
    },
  );

  app.delete('/api/admin/books/:id', requireStaffRoleMiddleware(['admin']), (req, res) => {
    const idx = digitalBooks.findIndex((b) => b.id === req.params.id);
    if (idx === -1) {
      res.status(404).json({ error: 'Buku digital tidak ditemukan.' });
      return;
    }
    const [removed] = digitalBooks.splice(idx, 1);
    res.json({ deletedId: removed.id });
  });

  app.post('/api/admin/scrape', requireStaffRoleMiddleware(['admin', 'librarian']), async (req, res) => {
    const { url, sampleHtml, maxBooks, useDummy } = req.body as {
      url?: string;
      sampleHtml?: string;
      maxBooks?: number;
      useDummy?: boolean;
    };
    const isDummyMode = Boolean(useDummy) || url?.trim() === 'dummy://kemendikdasmen';
    if (!isDummyMode && (!url || !url.trim())) {
      res.status(400).json({ error: 'URL sumber metadata wajib diisi.' });
      return;
    }

    const cleanUrl = (url || 'https://buku.kemendikdasmen.go.id/katalog/').trim();
    const limit = Math.min(20, Math.max(1, Number(maxBooks || 12)));

    if (!isDummyMode && !sampleHtml && !isSafePublicHttpUrlSyntax(cleanUrl)) {
      res.status(400).json({
        error: 'URL harus menggunakan http:// atau https:// publik yang valid.',
      });
      return;
    }

    try {
      // 0. Dummy scrape dataset harvested from https://buku.kemendikdasmen.go.id/
      if (isDummyMode) {
        const fixturePath = path.resolve(__dirname, 'shared/kemendikdasmen_dummy_scrape.json');
        const rawJson = fs.readFileSync(fixturePath, 'utf8');
        const dataset = parseSibiDummyDataset(JSON.parse(rawJson), limit);
        const addedBooks: DigitalBook[] = [];
        let skippedCount = 0;

        dataset.books.forEach((parsed, idx) => {
          const candidate = makeBookRecord(parsed, parsed.sourceUrl, digitalBooks.length + idx);
          const outcome = addBookIfNew(candidate);
          if (outcome.added) {
            addedBooks.push(outcome.book);
          } else {
            skippedCount += 1;
          }
        });

        const pdfCount = addedBooks.filter((b) => Boolean(b.pdfUrl)).length;
        const primaryBook = addedBooks[0] || digitalBooks[0];
        res.status(addedBooks.length > 0 ? 201 : 200).json({
          mode: 'dummy',
          addedCount: addedBooks.length,
          skippedCount,
          pdfCount,
          book: primaryBook,
          books: addedBooks,
          message:
            addedBooks.length > 0
              ? `Dummy scrape Kemendikdasmen selesai: ${addedBooks.length} buku (${pdfCount} PDF) dimuat ke rak digital${skippedCount > 0 ? `, ${skippedCount} sudah ada` : ''}.`
              : `Semua ${skippedCount} buku dari dataset dummy scrape Kemendikdasmen sudah ada di rak digital.`,
        });
        return;
      }

      // 1. Offline / custom sampleHtml branch
      if (sampleHtml?.trim()) {
        const extracted = extractMetadataFromHtml(sampleHtml.trim(), cleanUrl);
        const created = makeBookRecord(extracted, cleanUrl, digitalBooks.length);
        const outcome = addBookIfNew(created);
        res.status(outcome.added ? 201 : 200).json({
          mode: 'single',
          addedCount: outcome.added ? 1 : 0,
          skippedCount: outcome.added ? 0 : 1,
          pdfCount: outcome.book.pdfUrl ? 1 : 0,
          book: outcome.book,
          books: outcome.added ? [outcome.book] : [],
          message: outcome.added
            ? `Berhasil mengekstrak "${outcome.book.title}".`
            : `Buku "${outcome.book.title}" sudah ada di rak digital.`,
        });
        return;
      }

      // 2. Kemendikdasmen SIBI smart API extractor (single book or full catalog crawl)
      const sibiInfo = classifyKemendikdasmenUrl(cleanUrl);
      if (sibiInfo.isSibi) {
        const webOrigin = new URL(cleanUrl).origin;

        if (sibiInfo.mode === 'single' && sibiInfo.slug) {
          try {
            const payload = (await fetchSibiJson(
              `/api/catalogue/getDetails?slug=${encodeURIComponent(sibiInfo.slug)}`,
            )) as { results?: Record<string, unknown> | null };
            if (payload?.results && typeof payload.results === 'object' && payload.results.title) {
              const parsed = parseSibiBookRecord(payload.results, webOrigin);
              if (parsed) {
                const candidate = makeBookRecord(parsed, parsed.sourceUrl, digitalBooks.length);
                const outcome = addBookIfNew(candidate);
                res.status(outcome.added ? 201 : 200).json({
                  mode: 'single',
                  addedCount: outcome.added ? 1 : 0,
                  skippedCount: outcome.added ? 0 : 1,
                  pdfCount: outcome.book.pdfUrl ? 1 : 0,
                  book: outcome.book,
                  books: outcome.added ? [outcome.book] : [],
                  message: outcome.added
                    ? `Berhasil mengekstrak "${outcome.book.title}"${outcome.book.pdfUrl ? ' beserta dokumen PDF' : ''}.`
                    : `Buku "${outcome.book.title}" diperbarui & sudah ada di rak digital.`,
                });
                return;
              }
            }
          } catch {
            // Fall through to catalog crawl if slug wasn't a single book
          }
        }

        // Catalog index crawl (/katalog/ or category page)
        const [textbooksRes, nonTextbooksRes] = await Promise.allSettled([
          fetchSibiJson('/api/catalogue/getTextBooks?limit=25&offset=0'),
          fetchSibiJson('/api/catalogue/getNonTextBooks?limit=15&offset=0'),
        ]);

        const rawRecords: Record<string, unknown>[] = [];
        for (const result of [textbooksRes, nonTextbooksRes]) {
          if (result.status === 'fulfilled') {
            const data = result.value as { results?: unknown };
            if (Array.isArray(data?.results)) {
              for (const item of data.results) {
                if (item && typeof item === 'object') {
                  rawRecords.push(item as Record<string, unknown>);
                }
              }
            }
          }
        }

        if (rawRecords.length === 0) {
          const fallbackList = (await fetchSibiJson('/api/catalogue/getBooks?limit=50&offset=0')) as {
            results?: unknown;
          };
          if (Array.isArray(fallbackList?.results)) {
            for (const item of fallbackList.results) {
              if (item && typeof item === 'object') rawRecords.push(item as Record<string, unknown>);
            }
          }
        }

        const seenSlugs = new Set<string>();
        const addedBooks: DigitalBook[] = [];
        let skippedCount = 0;

        for (let i = 0; i < rawRecords.length && addedBooks.length < limit; i++) {
          const rec = rawRecords[i];
          if (rec.status && String(rec.status).toLowerCase() !== 'publish') continue;
          const parsed = parseSibiBookRecord(rec, webOrigin);
          if (!parsed || !parsed.pdfUrl) continue;
          if (seenSlugs.has(parsed.slug)) continue;
          seenSlugs.add(parsed.slug);

          const candidate = makeBookRecord(parsed, parsed.sourceUrl, digitalBooks.length + i);
          const outcome = addBookIfNew(candidate);
          if (outcome.added) {
            addedBooks.push(outcome.book);
          } else {
            skippedCount += 1;
          }
        }

        const pdfCount = addedBooks.filter((b) => Boolean(b.pdfUrl)).length;
        const primaryBook = addedBooks[0] || digitalBooks[0];
        res.status(addedBooks.length > 0 ? 201 : 200).json({
          mode: 'catalog',
          addedCount: addedBooks.length,
          skippedCount,
          pdfCount,
          book: primaryBook,
          books: addedBooks,
          message:
            addedBooks.length > 0
              ? `Berhasil menelusuri katalog Kemendikdasmen: ${addedBooks.length} buku (${pdfCount} PDF) ditambahkan${skippedCount > 0 ? `, ${skippedCount} sudah ada` : ''}.`
              : `Semua ${skippedCount} buku PDF teratas dari katalog ini sudah ada di rak digital.`,
        });
        return;
      }

      // 3. Direct PDF URL (robots.txt enforced)
      if (/\.pdf(\?|$)/i.test(cleanUrl)) {
        if (!(await isAllowedByRobotsTxt(cleanUrl))) {
          res.status(403).json({
            error: 'Scraping dibatalkan: URL dilarang oleh robots.txt server target (Disallow).',
          });
          return;
        }
        const headRes = await safeFetch(cleanUrl, { method: 'HEAD' }, 6000);
        const ct = (headRes.headers.get('content-type') || '').toLowerCase();
        if (!headRes.ok || (ct && !ct.includes('pdf') && !ct.includes('octet-stream'))) {
          res.status(400).json({ error: 'URL PDF tidak dapat diakses atau bukan berkas PDF valid.' });
          return;
        }
        const parsed = new URL(cleanUrl);
        const rawName = parsed.pathname.split('/').filter(Boolean).pop() || 'Dokumen PDF';
        const title = decodeURIComponent(rawName)
          .replace(/\.pdf$/i, '')
          .replace(/[-_]+/g, ' ')
          .trim();
        const candidate = makeBookRecord(
          {
            title: title || 'Dokumen PDF Terindeks',
            author: parsed.hostname,
            genre: mapSubjectToGenre(title),
            synopsis: `Dokumen PDF langsung dari ${cleanUrl}.`,
            coverUrl: null,
            pdfUrl: cleanUrl,
          },
          cleanUrl,
          digitalBooks.length,
        );
        const outcome = addBookIfNew(candidate);
        res.status(outcome.added ? 201 : 200).json({
          mode: 'single',
          addedCount: outcome.added ? 1 : 0,
          skippedCount: outcome.added ? 0 : 1,
          pdfCount: 1,
          book: outcome.book,
          books: outcome.added ? [outcome.book] : [],
          message: outcome.added
            ? `Berhasil menambahkan dokumen PDF "${outcome.book.title}".`
            : `Dokumen PDF "${outcome.book.title}" sudah ada di rak digital.`,
        });
        return;
      }

      // 4. Generic website: robots.txt compliance + ethical 1000-2500ms DOWNLOAD_DELAY + sub-folder traversal
      if (!(await isAllowedByRobotsTxt(cleanUrl))) {
        res.status(403).json({
          error: 'Scraping dibatalkan: URL dilarang oleh robots.txt server target (Disallow).',
        });
        return;
      }

      const pageRes = await safeFetch(cleanUrl, {
        headers: { Accept: 'text/html,application/xhtml+xml' },
      });
      if (!pageRes.ok) {
        res.status(502).json({ error: `Situs sumber merespons status ${pageRes.status}.` });
        return;
      }

      const htmlText = await pageRes.text();
      const extracted = extractMetadataFromHtml(htmlText, cleanUrl);
      const discovered = discoverCatalogLinksFromHtml(htmlText, cleanUrl);
      const isLikelyCatalog =
        (discovered.detailPageUrls.length >= 2 ||
          discovered.pdfUrls.length >= 2 ||
          discovered.subfolderUrls.length >= 1) &&
        !extracted.isbn;

      if (!isLikelyCatalog) {
        const candidate = makeBookRecord(extracted, cleanUrl, digitalBooks.length);
        const outcome = addBookIfNew(candidate);
        res.status(outcome.added ? 201 : 200).json({
          mode: 'single',
          addedCount: outcome.added ? 1 : 0,
          skippedCount: outcome.added ? 0 : 1,
          pdfCount: outcome.book.pdfUrl ? 1 : 0,
          book: outcome.book,
          books: outcome.added ? [outcome.book] : [],
          message: outcome.added
            ? `Berhasil mengekstrak "${outcome.book.title}"${outcome.book.pdfUrl ? ' beserta tautan PDF' : ''}.`
            : `Buku "${outcome.book.title}" sudah ada di rak digital.`,
        });
        return;
      }

      // Sub-folder & detail page traversal with robots.txt + random 1000-2500ms DOWNLOAD_DELAY
      const addedBooks: DigitalBook[] = [];
      let skippedCount = 0;
      const visitedPages = new Set<string>([cleanUrl]);
      const collectedPdfs = new Set<string>(discovered.pdfUrls);
      const folderQueue: Array<{ url: string; depth: number }> = [
        ...discovered.subfolderUrls.map((u) => ({ url: u, depth: 1 })),
        ...discovered.detailPageUrls.map((u) => ({ url: u, depth: 1 })),
      ];

      let fetchedPages = 0;
      while (folderQueue.length > 0 && fetchedPages < 12 && addedBooks.length < limit) {
        const nextItem = folderQueue.shift()!;
        if (visitedPages.has(nextItem.url) || nextItem.depth > 3) continue;
        visitedPages.add(nextItem.url);

        if (!(await isAllowedByRobotsTxt(nextItem.url))) {
          continue;
        }

        await sleepDownloadDelay();
        fetchedPages += 1;

        try {
          const r = await safeFetch(nextItem.url, {
            headers: { Accept: 'text/html,application/xhtml+xml' },
          }, 6000);
          if (!r.ok) continue;
          const childHtml = await r.text();
          const childLinks = discoverCatalogLinksFromHtml(childHtml, nextItem.url);
          for (const pdfLink of childLinks.pdfUrls) {
            collectedPdfs.add(pdfLink);
          }
          if (nextItem.depth < 3) {
            for (const sub of childLinks.subfolderUrls) {
              if (!visitedPages.has(sub)) folderQueue.push({ url: sub, depth: nextItem.depth + 1 });
            }
          }

          const childMeta = extractMetadataFromHtml(childHtml, nextItem.url);
          if (childMeta.pdfUrl || childMeta.isbn) {
            const candidate = makeBookRecord(
              childMeta,
              nextItem.url,
              digitalBooks.length + addedBooks.length,
            );
            const outcome = addBookIfNew(candidate);
            if (outcome.added) addedBooks.push(outcome.book);
            else skippedCount += 1;
          }
        } catch {
          // Ignore individual subfolder timeout
        }
      }

      for (const pdfLink of collectedPdfs) {
        if (addedBooks.length >= limit) break;
        if (!(await isAllowedByRobotsTxt(pdfLink))) continue;
        if (findDuplicateBook({ sourceUrl: pdfLink, pdfUrl: pdfLink, title: '' })) {
          continue;
        }
        const rawFile = decodeURIComponent(
          new URL(pdfLink).pathname.split('/').filter(Boolean).pop() || 'Dokumen PDF',
        )
          .replace(/\.pdf$/i, '')
          .replace(/[-_]+/g, ' ')
          .trim();
        const candidate = makeBookRecord(
          {
            title: rawFile || 'Dokumen PDF Terindeks',
            author: new URL(cleanUrl).hostname,
            genre: mapSubjectToGenre(rawFile),
            synopsis: `Dokumen PDF ditemukan pada sub-folder ${cleanUrl}.`,
            coverUrl: null,
            pdfUrl: pdfLink,
          },
          pdfLink,
          digitalBooks.length + addedBooks.length,
        );
        const outcome = addBookIfNew(candidate);
        if (outcome.added) addedBooks.push(outcome.book);
        else skippedCount += 1;
      }

      if (addedBooks.length === 0 && skippedCount === 0) {
        const fallback = makeBookRecord(extracted, cleanUrl, digitalBooks.length);
        const outcome = addBookIfNew(fallback);
        if (outcome.added) addedBooks.push(outcome.book);
        else skippedCount += 1;
      }

      const pdfCount = addedBooks.filter((b) => Boolean(b.pdfUrl)).length;
      res.status(addedBooks.length > 0 ? 201 : 200).json({
        mode: 'catalog',
        addedCount: addedBooks.length,
        skippedCount,
        pdfCount,
        book: addedBooks[0] || digitalBooks[0],
        books: addedBooks,
        message:
          addedBooks.length > 0
            ? `Berhasil menelusuri katalog & sub-folder: ${addedBooks.length} buku (${pdfCount} PDF) ditambahkan.`
            : `Semua ${skippedCount} buku dari halaman katalog ini sudah ada di rak digital.`,
      });
    } catch (err) {
      const msg = err instanceof Error ? err.message : 'Gagal mengekstrak metadata dari URL tersebut.';
      res.status(400).json({ error: msg });
    }
  });

  app.get('/api/admin/api-keys', requireStaffRoleMiddleware(['admin', 'librarian']), (_req, res) => {
    res.json(
      apiKeys.map((k) => ({
        id: k.id,
        label: k.label,
        institutionCode: k.institutionCode,
        previewKey: k.previewKey,
        lastUsedAt: k.lastUsedAt,
      })),
    );
  });

  app.post('/api/admin/api-keys', requireStaffRoleMiddleware(['admin']), (req, res) => {
    const { label, institutionCode } = req.body as { label?: string; institutionCode?: string };
    const cleanLabel = (label || 'LMS Institusi').trim();
    const cleanCode = (institutionCode || 'INST-01').trim().toUpperCase();
    const rawKey = `pt-lms-${crypto.randomBytes(16).toString('hex')}`;
    const entry: ApiKeyEntry = {
      id: `key-${Date.now()}`,
      label: cleanLabel,
      institutionCode: cleanCode,
      keyHash: hashApiKey(rawKey),
      previewKey: `${rawKey.slice(0, 11)}••••${rawKey.slice(-4)}`,
      isRevoked: false,
      lastUsedAt: null,
    };
    apiKeys.unshift(entry);
    res.status(201).json({
      id: entry.id,
      label: entry.label,
      institutionCode: entry.institutionCode,
      apiKey: rawKey,
    });
  });

  app.get('/api/v1/lms/loans', requireApiKeyMiddleware, (_req, res) => {
    const enriched = loans.map(recomputeLoanStatus);
    res.json({
      total: enriched.length,
      items: enriched,
    });
  });

  app.get('/api/v1/lms/books', requireApiKeyMiddleware, (_req, res) => {
    res.json({
      total: digitalBooks.length,
      items: digitalBooks.map((b) => ({
        id: b.id,
        title: b.title,
        author: b.author,
        genre: b.genre,
        isbn: b.isbn,
        language: b.language || 'id',
        publishedYear: b.publishedYear,
        pdfUrl: b.pdfUrl || null,
        sourceUrl: b.sourceUrl || null,
        isLinkValid: b.isLinkValid ?? null,
      })),
    });
  });

  app.post('/api/v1/lms/sync-users', requireApiKeyMiddleware, (req, res) => {
    const { institutionCode, users: incoming } = req.body as {
      institutionCode?: string;
      users?: Array<{
        externalLmsId: string;
        fullName: string;
        email: string;
        role?: 'admin' | 'librarian' | 'member';
      }>;
    };

    if (!institutionCode || !Array.isArray(incoming) || incoming.length === 0) {
      res.status(400).json({ error: 'institutionCode dan daftar users wajib diisi.' });
      return;
    }

    let syncedCount = 0;
    for (const entry of incoming) {
      if (!entry.externalLmsId || !entry.fullName || !entry.email) continue;
      const role =
        entry.role === 'librarian' || entry.role === 'member'
          ? entry.role
          : 'member';
      const existingIdx = users.findIndex((u) => u.externalLmsId === entry.externalLmsId);
      if (existingIdx >= 0) {
        users[existingIdx] = {
          ...users[existingIdx],
          fullName: entry.fullName,
          email: entry.email,
          role,
        };
      } else {
        users.push({
          id: `usr-${Date.now().toString().slice(-4)}-${syncedCount + 1}`,
          externalLmsId: entry.externalLmsId,
          fullName: entry.fullName,
          email: entry.email,
          role,
        });
      }
      syncedCount += 1;
    }

    res.json({
      syncedCount,
      institutionCode,
      totalUsers: users.length,
    });
  });

  // LMS iframe embedding delegates directly to unified ReaderView (/embed/:id) after token check
  app.get('/embed/book/:id', (req, res) => {
    const token = typeof req.query.token === 'string' ? req.query.token.trim() : '';
    if (!token || token.length < 6) {
      res
        .status(401)
        .send(
          '<!doctype html><html lang="id"><body style="font-family:sans-serif;padding:24px;"><h3>Akses Ditolak</h3><p>Parameter token JWT tidak valid atau kosong.</p></body></html>',
        );
      return;
    }

    const book = digitalBooks.find((b) => b.id === req.params.id);
    if (!book) {
      res
        .status(404)
        .send(
          '<!doctype html><html lang="id"><body style="font-family:sans-serif;padding:24px;"><h3>Buku Tidak Ditemukan</h3></body></html>',
        );
      return;
    }

    res.redirect(302, `/embed/${encodeURIComponent(book.id)}`);
  });

  // Server-side Gemini TTS (gemini-3.8-flash-lite-tts via v1beta) with Kemendikbud STYLE_PROMPTS
  app.post('/api/tts', async (req, res) => {
    const { text, bookId, bookLanguage, bookGenre, styleOverride, voiceName } = req.body as {
      text?: string;
      bookId?: string;
      bookLanguage?: string;
      bookGenre?: string;
      styleOverride?: string;
      voiceName?: string;
    };

    const rawText = typeof text === 'string' ? text.trim() : '';
    if (!rawText) {
      res.status(400).json({ error: 'Teks halaman untuk dibacakan tidak boleh kosong.' });
      return;
    }

    const matchedBook = bookId ? digitalBooks.find((b) => b.id === bookId) : undefined;
    const computed = buildGeminiTtsPayload(rawText, {
      bookLanguage: bookLanguage ?? matchedBook?.language,
      bookGenre: bookGenre ?? matchedBook?.genre,
    });

    const isValidOverride =
      typeof styleOverride === 'string' && Object.prototype.hasOwnProperty.call(STYLE_PROMPTS, styleOverride);
    const styleKey: TtsSectionStyleKey = isValidOverride
      ? (styleOverride as TtsSectionStyleKey)
      : computed.styleKey;
    const stylePrompt = STYLE_PROMPTS[styleKey];
    const language: 'id' | 'en' = styleKey === 'english' ? 'en' : computed.language;
    const annotatedText = computed.annotatedText;
    const safeVoice = voiceName && TTS_ALLOWED_VOICES.has(voiceName) ? voiceName : 'Kore';

    const cacheKey = crypto
      .createHash('sha256')
      .update(`${styleKey}|${safeVoice}|${annotatedText}`)
      .digest('hex');

    const cached = ttsAudioCache.get(cacheKey);
    if (cached) {
      // Refresh LRU ordering
      ttsAudioCache.delete(cacheKey);
      ttsAudioCache.set(cacheKey, cached);
      res.json({ ...cached, cached: true });
      return;
    }

    if (!ttsAi) {
      res.status(503).json({
        error: 'Layanan Gemini TTS belum dikonfigurasi pada server (GEMINI_API_KEY tidak tersedia).',
        code: 'GEMINI_KEY_MISSING',
        styleKey,
        stylePrompt,
        annotatedText,
        language,
      });
      return;
    }

    try {
      const response = await ttsAi.models.generateContent({
        model: 'gemini-3.8-flash-lite-tts',
        contents: [
          {
            role: 'user',
            parts: [
              {
                text: annotatedText,
                speechMetadata: {
                  style: stylePrompt,
                },
              },
            ],
          },
        ],
        config: {
          responseModalities: ['AUDIO'],
          speechConfig: {
            voiceConfig: {
              prebuiltVoiceConfig: {
                voiceName: safeVoice,
              },
            },
          },
        },
      });

      const base64Audio =
        response.candidates?.[0]?.content?.parts?.[0]?.inlineData?.data;

      if (!base64Audio) {
        res.status(502).json({
          error: 'Model Gemini TTS tidak mengembalikan data audio.',
          styleKey,
          stylePrompt,
          annotatedText,
          language,
        });
        return;
      }

      const entry: CachedTtsEntry = {
        audioBase64: base64Audio,
        mimeType: 'audio/wav',
        styleKey,
        stylePrompt,
        annotatedText,
        language,
      };

      if (ttsAudioCache.size >= 24) {
        const oldestKey = ttsAudioCache.keys().next().value;
        if (oldestKey) ttsAudioCache.delete(oldestKey);
      }
      ttsAudioCache.set(cacheKey, entry);

      res.json({ ...entry, cached: false });
    } catch (err) {
      const statusCandidate =
        err && typeof err === 'object' && 'status' in err && typeof (err as { status?: unknown }).status === 'number'
          ? (err as { status: number }).status
          : 502;
      const safeStatus = statusCandidate >= 400 && statusCandidate < 600 ? statusCandidate : 502;
      const msg =
        err instanceof Error
          ? err.message
          : 'Gagal menghasilkan audio Gemini TTS dari server.';
      res.status(safeStatus).json({
        error: msg,
        styleKey,
        stylePrompt,
        annotatedText,
        language,
      });
    }
  });

  if (process.env.NODE_ENV === 'production') {
    const distPath = path.resolve(__dirname, 'dist');
    app.use(express.static(distPath));
    app.get('*', (_req, res) => {
      res.sendFile(path.join(distPath, 'index.html'));
    });
  } else {
    const vitePromise = createViteServer({
      server: {
        middlewareMode: true,
        hmr: process.env.DISABLE_HMR === 'true' ? false : undefined,
      },
      appType: 'spa',
    });
    vitePromise.catch((err) => {
      console.error('Gagal menginisialisasi Vite middleware:', err);
      process.exit(1);
    });
    app.use(async (req, res, next) => {
      try {
        const vite = await vitePromise;
        vite.middlewares(req, res, next);
      } catch (err) {
        next(err);
      }
    });
  }

  app.listen(PORT, '0.0.0.0', () => {
    console.log(`Pustaka Literasi berjalan di http://localhost:${PORT}`);
  });
}

startServer().catch((err) => {
  console.error('Gagal memulai server:', err);
  process.exit(1);
});
