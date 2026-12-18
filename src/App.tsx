import { useCallback, useEffect, useState } from 'react';
import { Search, ShieldCheck, SlidersHorizontal, User } from 'lucide-react';
import { BookshelfView } from './components/BookshelfView';
import { LibraryManagementStudio } from './components/LibraryManagementStudio';
import { LoginView, type StaffUser } from './components/LoginView';
import { ReaderView } from './components/PdfReaderModal';
import { PustakaLogo } from './components/PustakaLogo';
import {
  parseAppRoute,
  type CmsStats,
  type DigitalBook,
  type LibraryUser,
  type LoanRecord,
  type PhysicalBook,
  type ReservationRecord,
} from './lib/libraryLogic';

type AppRoute =
  | '/'
  | '/loans'
  | '/librarian'
  | '/admin'
  | '/login'
  | `/read/${string}`
  | `/embed/${string}`;

function normalizePathToRoute(pathname: string): AppRoute {
  const parsed = parseAppRoute(pathname);
  if (parsed.kind === 'loans') return '/loans';
  if (parsed.kind === 'admin') return '/admin';
  if (parsed.kind === 'librarian') return '/librarian';
  if (parsed.kind === 'login') return '/login';
  if (parsed.kind === 'read') return `/read/${encodeURIComponent(parsed.bookId)}`;
  if (parsed.kind === 'embed') return `/embed/${encodeURIComponent(parsed.bookId)}`;
  return '/';
}

export default function App() {
  const [requestedRoute, setRequestedRoute] = useState<AppRoute>(() =>
    normalizePathToRoute(window.location.pathname),
  );
  const [intendedRoute, setIntendedRoute] = useState<'/admin' | '/librarian'>('/admin');

  // Strict in-memory RBAC session (never stored in localStorage/sessionStorage)
  const [authToken, setAuthToken] = useState<string | null>(null);
  const [staffUser, setStaffUser] = useState<StaffUser | null>(null);

  // Digital Bookshelf State
  const [books, setBooks] = useState<DigitalBook[]>([]);
  const [booksLoading, setBooksLoading] = useState(true);
  const [booksError, setBooksError] = useState<string | null>(null);
  const [selectedGenre, setSelectedGenre] = useState('Semua');
  const [selectedLanguage, setSelectedLanguage] = useState('Semua');
  const [selectedLetter, setSelectedLetter] = useState('');
  const [searchQuery, setSearchQuery] = useState('');
  const [sortOrder, setSortOrder] = useState<'featured' | 'az' | 'za' | 'year'>('featured');
  const [page, setPage] = useState(1);
  const [totalPages, setTotalPages] = useState(1);
  const [totalBooks, setTotalBooks] = useState(0);
  const [activeBook, setActiveBook] = useState<DigitalBook | null>(null);
  const [showFilterBar, setShowFilterBar] = useState(false);
  const [drawerOpen, setDrawerOpen] = useState(false);

  // Admin Books Table State
  const [adminBooks, setAdminBooks] = useState<DigitalBook[]>([]);
  const [adminLoading, setAdminLoading] = useState(false);
  const [cmsStats, setCmsStats] = useState<CmsStats | null>(null);

  // Loans & Physical Circulation State
  const [users, setUsers] = useState<LibraryUser[]>([]);
  const [physicalBooks, setPhysicalBooks] = useState<PhysicalBook[]>([]);
  const [loans, setLoans] = useState<LoanRecord[]>([]);
  const [reservations, setReservations] = useState<ReservationRecord[]>([]);

  const navigate = useCallback((route: AppRoute) => {
    if (route === '/admin' || route === '/librarian') {
      setIntendedRoute(route);
    }
    setRequestedRoute(route);
    if (window.location.pathname !== route) {
      window.history.pushState(null, '', route);
    }
  }, []);

  useEffect(() => {
    const onPopState = () => {
      setRequestedRoute(normalizePathToRoute(window.location.pathname));
    };
    window.addEventListener('popstate', onPopState);
    return () => window.removeEventListener('popstate', onPopState);
  }, []);

  // Strict RBAC route enforcement: redirect unauthenticated or insufficient role directly to /login
  const isAuthorizedForLibrarian = Boolean(
    authToken && staffUser && (staffUser.role === 'librarian' || staffUser.role === 'admin'),
  );
  const isAuthorizedForAdmin = Boolean(authToken && staffUser && staffUser.role === 'admin');

  const activeRoute: AppRoute =
    requestedRoute === '/admin' && !isAuthorizedForAdmin
      ? '/login'
      : requestedRoute === '/librarian' && !isAuthorizedForLibrarian
        ? '/login'
        : requestedRoute;

  useEffect(() => {
    if (requestedRoute === '/admin' && !isAuthorizedForAdmin) {
      setIntendedRoute('/admin');
      if (window.location.pathname !== '/login') {
        window.history.replaceState(null, '', '/login');
      }
    } else if (requestedRoute === '/librarian' && !isAuthorizedForLibrarian) {
      setIntendedRoute('/librarian');
      if (window.location.pathname !== '/login') {
        window.history.replaceState(null, '', '/login');
      }
    }
  }, [requestedRoute, isAuthorizedForAdmin, isAuthorizedForLibrarian]);

  const fetchDigitalBooks = useCallback(async () => {
    setBooksLoading(true);
    setBooksError(null);
    try {
      const params = new URLSearchParams({
        genre: selectedGenre,
        language: selectedLanguage,
        letter: selectedLetter,
        q: searchQuery,
        sort: sortOrder,
        page: String(page),
        per_page: '50',
      });
      const res = await fetch(`/api/books/digital?${params.toString()}`);
      if (!res.ok) throw new Error('Gagal memuat katalog digital');
      const data = (await res.json()) as {
        items: DigitalBook[];
        total: number;
        page: number;
        totalPages: number;
      };
      setBooks(data.items);
      setTotalBooks(data.total);
      setPage(data.page);
      setTotalPages(data.totalPages);
    } catch {
      setBooksError('Tidak dapat terhubung ke katalog perpustakaan.');
    } finally {
      setBooksLoading(false);
    }
  }, [selectedGenre, selectedLanguage, selectedLetter, searchQuery, sortOrder, page]);

  const fetchCirculationData = useCallback(async () => {
    try {
      const requests: Array<Promise<globalThis.Response | null>> = [
        authToken
          ? fetch('/api/users', { headers: { Authorization: `Bearer ${authToken}` } })
          : Promise.resolve(null),
        fetch('/api/books/physical'),
        fetch('/api/loans'),
        fetch('/api/reservations'),
      ];
      const [uRes, pRes, lRes, rRes] = await Promise.all(requests);
      if (uRes && uRes.ok) {
        setUsers(await uRes.json());
      } else if (!authToken) {
        setUsers([]);
      }
      if (pRes && pRes.ok) setPhysicalBooks(await pRes.json());
      if (lRes && lRes.ok) setLoans(await lRes.json());
      if (rRes && rRes.ok) setReservations(await rRes.json());
    } catch {
      // Handled silently
    }
  }, [authToken]);

  const fetchAdminBooks = useCallback(async () => {
    if (!authToken) return;
    setAdminLoading(true);
    try {
      const res = await fetch('/api/admin/books', {
        headers: { Authorization: `Bearer ${authToken}` },
      });
      if (res.ok) {
        setAdminBooks(await res.json());
      }
    } finally {
      setAdminLoading(false);
    }
  }, [authToken]);

  const fetchCmsStats = useCallback(async () => {
    if (!authToken) return;
    try {
      const res = await fetch('/api/admin/stats', {
        headers: { Authorization: `Bearer ${authToken}` },
      });
      if (res.ok) {
        setCmsStats(await res.json());
      }
    } catch {
      // Handled silently
    }
  }, [authToken]);

  useEffect(() => {
    void fetchDigitalBooks();
  }, [fetchDigitalBooks]);

  useEffect(() => {
    void fetchCirculationData();
  }, [fetchCirculationData]);

  useEffect(() => {
    if (authToken && (isAuthorizedForAdmin || isAuthorizedForLibrarian)) {
      void fetchAdminBooks();
      void fetchCmsStats();
    }
  }, [authToken, isAuthorizedForAdmin, isAuthorizedForLibrarian, fetchAdminBooks, fetchCmsStats]);

  function getAuthHeaders(extra: Record<string, string> = {}): Record<string, string> {
    return authToken
      ? { ...extra, Authorization: `Bearer ${authToken}` }
      : extra;
  }

  async function handleCreateLoan(payload: {
    userId: string;
    bookPhysicalId?: string;
    manualTitle?: string;
    manualIsbn?: string;
    manualAuthor?: string;
    durationDays: number;
  }): Promise<string | null> {
    const res = await fetch('/api/loans', {
      method: 'POST',
      headers: getAuthHeaders({ 'Content-Type': 'application/json' }),
      body: JSON.stringify(payload),
    });
    if (!res.ok) {
      const err = (await res.json().catch(() => ({}))) as { error?: string };
      return err.error || 'Gagal mencatat peminjaman.';
    }
    await fetchCirculationData();
    return null;
  }

  async function handleReturnLoan(loanId: string) {
    await fetch(`/api/loans/${loanId}/return`, {
      method: 'POST',
      headers: getAuthHeaders(),
    });
    await fetchCirculationData();
  }

  async function handleDeleteLoan(loanId: string) {
    await fetch(`/api/loans/${loanId}`, {
      method: 'DELETE',
      headers: getAuthHeaders(),
    });
    await fetchCirculationData();
  }

  async function handleCreateReservation(payload: {
    userId: string;
    bookPhysicalId: string;
  }): Promise<string | null> {
    const res = await fetch('/api/reservations', {
      method: 'POST',
      headers: getAuthHeaders({ 'Content-Type': 'application/json' }),
      body: JSON.stringify(payload),
    });
    if (!res.ok) {
      const err = (await res.json().catch(() => ({}))) as { error?: string };
      return err.error || 'Gagal membuat reservasi.';
    }
    await fetchCirculationData();
    return null;
  }

  async function handleUpdateReservation(id: string, status: 'fulfilled' | 'cancelled') {
    await fetch(`/api/reservations/${id}`, {
      method: 'PATCH',
      headers: getAuthHeaders({ 'Content-Type': 'application/json' }),
      body: JSON.stringify({ status }),
    });
    await fetchCirculationData();
  }

  async function handleScrapeBook(
    url: string,
    options?: { useDummy?: boolean },
  ): Promise<{ ok: boolean; message: string }> {
    if (!authToken) {
      navigate('/login');
      return {
        ok: false,
        message: 'Silakan masuk sebagai Pustakawan atau Admin terlebih dahulu.',
      };
    }
    const res = await fetch('/api/admin/scrape', {
      method: 'POST',
      headers: getAuthHeaders({ 'Content-Type': 'application/json' }),
      body: JSON.stringify({ url, useDummy: Boolean(options?.useDummy) }),
    });
    const data = (await res.json().catch(() => ({}))) as {
      error?: string;
      message?: string;
    };
    if (!res.ok) {
      return {
        ok: false,
        message: data.error || 'Gagal mengekstrak metadata dari URL tersebut.',
      };
    }
    setSelectedGenre('Semua');
    setSelectedLanguage('Semua');
    setSelectedLetter('');
    setSearchQuery('');
    setPage(1);
    await fetchDigitalBooks();
    if (isAuthorizedForAdmin) {
      await fetchAdminBooks();
    }
    return {
      ok: true,
      message: data.message || 'Metadata dan dokumen PDF berhasil ditambahkan ke rak digital.',
    };
  }

  async function handleCheckSingleBookHealth(bookId: string) {
    const res = await fetch(`/api/admin/books/${encodeURIComponent(bookId)}/health-check`, {
      method: 'POST',
      headers: getAuthHeaders(),
    });
    if (res.ok) {
      const updated = (await res.json()) as DigitalBook;
      setAdminBooks((prev) => prev.map((b) => (b.id === updated.id ? updated : b)));
    }
  }

  async function handleCheckAllBookHealth(): Promise<{
    checkedCount: number;
    validCount: number;
    brokenCount: number;
  } | null> {
    const res = await fetch('/api/admin/books/health-check', {
      method: 'POST',
      headers: getAuthHeaders(),
    });
    if (!res.ok) return null;
    const data = (await res.json()) as {
      checkedCount: number;
      validCount: number;
      brokenCount: number;
      books: DigitalBook[];
    };
    setAdminBooks(data.books);
    return {
      checkedCount: data.checkedCount,
      validCount: data.validCount,
      brokenCount: data.brokenCount,
    };
  }

  async function handleCreateDigitalBook(payload: Partial<DigitalBook>): Promise<string | null> {
    const res = await fetch('/api/admin/books', {
      method: 'POST',
      headers: getAuthHeaders({ 'Content-Type': 'application/json' }),
      body: JSON.stringify(payload),
    });
    if (!res.ok) {
      const err = (await res.json().catch(() => ({}))) as { error?: string };
      return err.error || 'Gagal menambahkan e-book.';
    }
    await fetchDigitalBooks();
    await fetchAdminBooks();
    await fetchCmsStats();
    return null;
  }

  async function handleUpdateDigitalBook(id: string, payload: Partial<DigitalBook>): Promise<string | null> {
    const res = await fetch(`/api/admin/books/${encodeURIComponent(id)}`, {
      method: 'PUT',
      headers: getAuthHeaders({ 'Content-Type': 'application/json' }),
      body: JSON.stringify(payload),
    });
    if (!res.ok) {
      const err = (await res.json().catch(() => ({}))) as { error?: string };
      return err.error || 'Gagal memperbarui e-book.';
    }
    await fetchDigitalBooks();
    await fetchAdminBooks();
    await fetchCmsStats();
    return null;
  }

  async function handleDeleteDigitalBook(bookId: string) {
    const res = await fetch(`/api/admin/books/${encodeURIComponent(bookId)}`, {
      method: 'DELETE',
      headers: getAuthHeaders(),
    });
    if (res.ok) {
      setAdminBooks((prev) => prev.filter((b) => b.id !== bookId));
      await fetchDigitalBooks();
      await fetchCmsStats();
    }
  }

  async function handleCreatePhysicalBook(payload: Partial<PhysicalBook>): Promise<string | null> {
    const res = await fetch('/api/books/physical', {
      method: 'POST',
      headers: getAuthHeaders({ 'Content-Type': 'application/json' }),
      body: JSON.stringify(payload),
    });
    if (!res.ok) {
      const err = (await res.json().catch(() => ({}))) as { error?: string };
      return err.error || 'Gagal menambahkan buku fisik.';
    }
    await fetchCirculationData();
    await fetchCmsStats();
    return null;
  }

  async function handleUpdatePhysicalBook(id: string, payload: Partial<PhysicalBook>): Promise<string | null> {
    const res = await fetch(`/api/books/physical/${encodeURIComponent(id)}`, {
      method: 'PUT',
      headers: getAuthHeaders({ 'Content-Type': 'application/json' }),
      body: JSON.stringify(payload),
    });
    if (!res.ok) {
      const err = (await res.json().catch(() => ({}))) as { error?: string };
      return err.error || 'Gagal memperbarui buku fisik.';
    }
    await fetchCirculationData();
    await fetchCmsStats();
    return null;
  }

  async function handleDeletePhysicalBook(id: string): Promise<string | null> {
    const res = await fetch(`/api/books/physical/${encodeURIComponent(id)}`, {
      method: 'DELETE',
      headers: getAuthHeaders(),
    });
    if (!res.ok) {
      const err = (await res.json().catch(() => ({}))) as { error?: string };
      return err.error || 'Gagal menghapus buku fisik.';
    }
    await fetchCirculationData();
    await fetchCmsStats();
    return null;
  }

  async function handleCreateUser(payload: Partial<LibraryUser>): Promise<string | null> {
    const res = await fetch('/api/users', {
      method: 'POST',
      headers: getAuthHeaders({ 'Content-Type': 'application/json' }),
      body: JSON.stringify(payload),
    });
    if (!res.ok) {
      const err = (await res.json().catch(() => ({}))) as { error?: string };
      return err.error || 'Gagal mendaftarkan anggota.';
    }
    await fetchCirculationData();
    await fetchCmsStats();
    return null;
  }

  async function handleDeleteUser(id: string): Promise<string | null> {
    const res = await fetch(`/api/users/${encodeURIComponent(id)}`, {
      method: 'DELETE',
      headers: getAuthHeaders(),
    });
    if (!res.ok) {
      const err = (await res.json().catch(() => ({}))) as { error?: string };
      return err.error || 'Gagal menghapus anggota.';
    }
    await fetchCirculationData();
    await fetchCmsStats();
    return null;
  }

  const handleRefreshAll = useCallback(async () => {
    await Promise.allSettled([
      fetchDigitalBooks(),
      fetchCirculationData(),
      fetchAdminBooks(),
      fetchCmsStats(),
    ]);
  }, [fetchDigitalBooks, fetchCirculationData, fetchAdminBooks, fetchCmsStats]);

  async function handleSyncLmsUsers(apiKey: string, institutionCode: string): Promise<string> {
    const res = await fetch('/api/v1/lms/sync-users', {
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
        'X-API-Key': apiKey,
      },
      body: JSON.stringify({
        institutionCode,
        users: [
          {
            externalLmsId: 'LMS-2026-099',
            fullName: 'Dewi Anggraini',
            email: 'dewi.anggraini@kampus.ac.id',
            role: 'member',
          },
        ],
      }),
    });
    if (!res.ok) {
      return 'Autentikasi X-API-Key ditolak (401 Unauthorized).';
    }
    const data = (await res.json()) as { syncedCount: number; totalUsers: number };
    await fetchCirculationData();
    return `Berhasil menyinkronkan ${data.syncedCount} pengguna LMS (Total: ${data.totalUsers} anggota).`;
  }

  async function handleFetchLmsEndpoint(
    apiKey: string,
    endpoint: 'loans' | 'books',
  ): Promise<string> {
    const res = await fetch(`/api/v1/lms/${endpoint}`, {
      headers: { 'X-API-Key': apiKey },
    });
    if (!res.ok) {
      return `Endpoint LMS /api/v1/lms/${endpoint} menolak kunci (${res.status}).`;
    }
    const data = (await res.json()) as { total?: number };
    return endpoint === 'books'
      ? `GET /api/v1/lms/books sukses: ${data.total ?? 0} buku digital siap ditarik LMS.`
      : `GET /api/v1/lms/loans sukses: ${data.total ?? 0} transaksi peminjaman ditarik LMS.`;
  }

  async function handleGenerateLmsKey(): Promise<string | null> {
    if (!authToken) return null;
    const res = await fetch('/api/admin/api-keys', {
      method: 'POST',
      headers: getAuthHeaders({ 'Content-Type': 'application/json' }),
      body: JSON.stringify({ label: 'LMS Institusi', institutionCode: 'INST-01' }),
    });
    if (!res.ok) return null;
    const data = (await res.json()) as { apiKey?: string };
    return data.apiKey || null;
  }

  async function handleResetSystem(
    currentPassword: string,
    confirmPassword: string,
  ): Promise<string | null> {
    const res = await fetch('/api/admin/reset-system', {
      method: 'POST',
      headers: getAuthHeaders({ 'Content-Type': 'application/json' }),
      body: JSON.stringify({ currentPassword, confirmPassword }),
    });
    if (!res.ok) {
      const err = (await res.json().catch(() => ({}))) as { error?: string };
      return err.error || 'Gagal mereset data sistem.';
    }
    setActiveBook(null);
    setAdminBooks([]);
    setBooks([]);
    setTotalBooks(0);
    setTotalPages(1);
    setPage(1);
    setUsers([]);
    setPhysicalBooks([]);
    setLoans([]);
    setReservations([]);
    await handleRefreshAll();
    return null;
  }

  function handleLogout() {
    setAuthToken(null);
    setStaffUser(null);
    setAdminBooks([]);
    setUsers([]);
    setCmsStats(null);
    if (activeRoute === '/admin' || activeRoute === '/librarian') {
      navigate('/');
    }
  }

  const parsedActiveRoute = parseAppRoute(activeRoute);
  const isReaderRoute = parsedActiveRoute.kind === 'read' || parsedActiveRoute.kind === 'embed';
  const isEmbedRoute = parsedActiveRoute.kind === 'embed';
  const readerBookId =
    parsedActiveRoute.kind === 'read' || parsedActiveRoute.kind === 'embed'
      ? parsedActiveRoute.bookId
      : activeBook?.id ?? null;
  const resolvedReaderBook =
    activeBook && (!readerBookId || activeBook.id === readerBookId)
      ? activeBook
      : books.find((b) => b.id === readerBookId) ?? null;

  const isPublicWoodView = activeRoute === '/' && !isReaderRoute;
  const isStaffStudioView =
    (activeRoute === '/admin' || activeRoute === '/librarian') && Boolean(staffUser);

  function scrollToSection(id: string) {
    if (activeRoute !== '/') {
      navigate('/');
      setTimeout(() => {
        document.getElementById(id)?.scrollIntoView({ behavior: 'smooth', block: 'start' });
      }, 120);
    } else {
      document.getElementById(id)?.scrollIntoView({ behavior: 'smooth', block: 'start' });
    }
  }

  return (
    <div
      className={`min-h-[100dvh] w-full max-w-none mx-0 px-0 flex flex-col transition-colors duration-200 overflow-x-hidden ${
        isPublicWoodView
          ? 'wood-cabinet-wall text-stone-900'
          : 'bg-gradient-to-br from-slate-50 via-cyan-50/40 to-amber-50/30 text-slate-900'
      }`}
    >
      {/* Unified Public Navigation Bar (hidden inside Staff Studio and Unified Reader / Embed routes) */}
      {!isStaffStudioView && !isReaderRoute && (
      <header
        className={`sticky top-0 z-30 w-full max-w-none mx-0 px-0 transition-colors ${
          isPublicWoodView
            ? 'bg-gradient-to-b from-[#452408]/70 via-[#5E330D]/45 to-[#5E330D]/25 backdrop-blur-md border-b border-white/20 text-white'
            : 'bg-white/95 backdrop-blur-md border-b border-stone-200 text-stone-900'
        }`}
      >
        <div className="w-full max-w-none mx-0 px-2 sm:px-4 h-16 flex items-center justify-between gap-2 lg:gap-6">
          {/* Zone 1: Brand Title */}
          <a
            href="/"
            onClick={(e) => {
              e.preventDefault();
              setShowFilterBar(false);
              setSelectedGenre('Semua');
              setSelectedLanguage('Semua');
              setSelectedLetter('');
              setSearchQuery('');
              setPage(1);
              navigate('/');
              window.scrollTo({ top: 0, behavior: 'smooth' });
            }}
            className={`inline-flex items-center gap-1.5 sm:gap-2 text-sm sm:text-lg font-bold tracking-tight whitespace-nowrap shrink-0 ${
              isPublicWoodView ? 'text-white drop-shadow-xs' : 'text-stone-900'
            }`}
          >
            <PustakaLogo
              variant={isPublicWoodView ? 'wood' : 'light'}
              className="w-6 h-6 sm:w-7 sm:h-7 shrink-0"
            />
            <span>Pustaka Literasi</span>
          </a>

          {/* Zone 2: Unified Public Navigation Links (lg+) */}
          <nav className="hidden lg:flex items-center gap-4 xl:gap-6 text-xs xl:text-sm font-medium" aria-label="Navigasi Utama">
            <button
              type="button"
              onClick={() => {
                setShowFilterBar(false);
                navigate('/');
                window.scrollTo({ top: 0, behavior: 'smooth' });
              }}
              className={`whitespace-nowrap shrink-0 pb-0.5 transition-colors cursor-pointer ${
                activeRoute === '/' && !showFilterBar
                  ? isPublicWoodView
                    ? 'text-white border-b-2 border-amber-200 font-semibold'
                    : 'text-stone-900 border-b-2 border-[#E07A2B] font-semibold'
                  : isPublicWoodView
                    ? 'text-amber-50/90 hover:text-white'
                    : 'text-stone-600 hover:text-stone-900'
              }`}
            >
              Beranda
            </button>
            <button
              type="button"
              onClick={() => scrollToSection('rak-koleksi')}
              className={`whitespace-nowrap shrink-0 pb-0.5 transition-colors cursor-pointer ${
                isPublicWoodView ? 'text-amber-50/90 hover:text-white' : 'text-stone-600 hover:text-stone-900'
              }`}
            >
              Koleksi
            </button>
            <button
              type="button"
              onClick={() => {
                if (activeRoute !== '/') {
                  navigate('/');
                  setShowFilterBar(true);
                } else {
                  setShowFilterBar((prev) => !prev);
                }
              }}
              className={`whitespace-nowrap shrink-0 pb-0.5 transition-colors cursor-pointer ${
                activeRoute === '/' && showFilterBar
                  ? isPublicWoodView
                    ? 'text-white border-b-2 border-amber-200 font-semibold'
                    : 'text-stone-900 border-b-2 border-[#E07A2B] font-semibold'
                  : isPublicWoodView
                    ? 'text-amber-50/90 hover:text-white'
                    : 'text-stone-600 hover:text-stone-900'
              }`}
            >
              Kategori
            </button>
            <button
              type="button"
              onClick={() => scrollToSection('rak-rekomendasi')}
              className={`whitespace-nowrap shrink-0 pb-0.5 transition-colors cursor-pointer ${
                isPublicWoodView ? 'text-amber-50/90 hover:text-white' : 'text-stone-600 hover:text-stone-900'
              }`}
            >
              Rekomendasi
            </button>
            <button
              type="button"
              onClick={() => navigate('/loans')}
              className={`whitespace-nowrap shrink-0 pb-0.5 transition-colors cursor-pointer ${
                activeRoute === '/loans'
                  ? isPublicWoodView
                    ? 'text-white border-b-2 border-amber-200 font-semibold'
                    : 'text-stone-900 border-b-2 border-[#E07A2B] font-semibold'
                  : isPublicWoodView
                    ? 'text-amber-50/90 hover:text-white'
                    : 'text-stone-600 hover:text-stone-900'
              }`}
            >
              Peminjaman & Reservasi
            </button>
          </nav>

          {/* Zone 3: Search + Mobile/Tablet Category + Clean Masuk + Drawer Trigger */}
          <div className="flex items-center gap-1.5 sm:gap-2 shrink-0">
            {activeRoute === '/' && (
              <div className="relative hidden sm:block">
                <Search className="w-3.5 h-3.5 text-stone-500 absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none" />
                <input
                  type="search"
                  aria-label="Cari judul atau penulis"
                  placeholder="Cari buku..."
                  value={searchQuery}
                  onChange={(e) => {
                    setSearchQuery(e.target.value);
                    setPage(1);
                  }}
                  className={`w-32 xl:w-52 pl-8 pr-3 py-1.5 text-xs rounded-full focus:outline-none focus-visible:ring-2 focus-visible:ring-amber-300 ${
                    isPublicWoodView
                      ? 'bg-white/95 text-stone-900 border border-white/80 placeholder:text-stone-500 shadow-xs'
                      : 'bg-stone-50 text-stone-900 border border-stone-200'
                  }`}
                />
              </div>
            )}

            {activeRoute === '/' && (
              <button
                type="button"
                onClick={() => setShowFilterBar((prev) => !prev)}
                aria-label="Buka filter kategori"
                className="lg:hidden inline-flex items-center gap-1 px-2 sm:px-2.5 py-1.5 text-xs font-semibold rounded-full bg-white/90 text-[#2A1809] shadow-xs whitespace-nowrap cursor-pointer"
              >
                <SlidersHorizontal className="w-3.5 h-3.5" />
                <span className="hidden sm:inline">Kategori</span>
              </button>
            )}

            {staffUser ? (
              <button
                type="button"
                onClick={() => navigate(staffUser.role === 'admin' ? '/admin' : '/librarian')}
                className={`inline-flex items-center gap-1.5 px-3 sm:px-3.5 py-1.5 text-xs font-semibold rounded-full transition-colors whitespace-nowrap shrink-0 cursor-pointer ${
                  isPublicWoodView
                    ? 'bg-white/95 text-teal-900 hover:bg-white shadow-xs'
                    : 'bg-teal-50 text-teal-900 border border-teal-200 hover:bg-teal-100'
                }`}
              >
                <ShieldCheck className="w-3.5 h-3.5" />
                <span>Panel Pengelola</span>
              </button>
            ) : (
              <button
                type="button"
                onClick={() => navigate('/login')}
                className={`inline-flex items-center gap-1.5 px-2.5 sm:px-3.5 py-1.5 text-xs font-semibold rounded-full transition-colors whitespace-nowrap shrink-0 cursor-pointer ${
                  isPublicWoodView
                    ? 'bg-white/95 text-[#2A1809] hover:bg-white shadow-xs'
                    : 'bg-stone-900 text-white hover:bg-stone-800'
                }`}
              >
                <User className="w-3.5 h-3.5" />
                <span>Masuk</span>
              </button>
            )}

            <button
              type="button"
              aria-label="Buka menu navigasi"
              onClick={() => setDrawerOpen((prev) => !prev)}
              className={
                isPublicWoodView
                  ? 'lg:hidden px-2.5 sm:px-3 py-1.5 text-xs font-semibold rounded-full bg-stone-900/75 border border-white/25 text-white hover:bg-stone-900 whitespace-nowrap cursor-pointer'
                  : 'lg:hidden px-2.5 sm:px-3 py-1.5 text-xs font-semibold rounded-full bg-stone-100 border border-stone-300 text-stone-900 hover:bg-stone-200 whitespace-nowrap cursor-pointer'
              }
            >
              Menu
            </button>
          </div>
        </div>
      </header>
      )}

      {drawerOpen && !isStaffStudioView && !isReaderRoute && (
        <div
          className="fixed inset-0 z-50 flex justify-end bg-black/45 backdrop-blur-xs"
          onClick={() => setDrawerOpen(false)}
        >
          <aside
            className="h-full w-72 max-w-[85vw] bg-white border-l border-stone-200 shadow-2xl p-5 flex flex-col gap-4"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center justify-between pb-3 border-b border-stone-200">
              <h2 className="text-sm font-bold text-stone-900">Menu Pustaka Literasi</h2>
              <button
                type="button"
                className="text-xs font-semibold text-stone-500 hover:text-stone-900 cursor-pointer"
                onClick={() => setDrawerOpen(false)}
              >
                Tutup
              </button>
            </div>
            <nav className="flex flex-col gap-1.5 text-sm font-medium">
              <button
                type="button"
                className="text-left px-3 py-2.5 rounded-lg text-stone-800 hover:bg-amber-50 font-semibold cursor-pointer"
                onClick={() => {
                  setDrawerOpen(false);
                  setShowFilterBar(false);
                  navigate('/');
                  window.scrollTo({ top: 0, behavior: 'smooth' });
                }}
              >
                Beranda
              </button>
              <button
                type="button"
                className="text-left px-3 py-2.5 rounded-lg text-stone-700 hover:bg-stone-100 cursor-pointer"
                onClick={() => {
                  setDrawerOpen(false);
                  scrollToSection('rak-koleksi');
                }}
              >
                Koleksi
              </button>
              <button
                type="button"
                className="text-left px-3 py-2.5 rounded-lg text-stone-700 hover:bg-stone-100 cursor-pointer"
                onClick={() => {
                  setDrawerOpen(false);
                  if (activeRoute !== '/') navigate('/');
                  setShowFilterBar(true);
                }}
              >
                Kategori
              </button>
              <button
                type="button"
                className="text-left px-3 py-2.5 rounded-lg text-stone-700 hover:bg-stone-100 cursor-pointer"
                onClick={() => {
                  setDrawerOpen(false);
                  scrollToSection('rak-rekomendasi');
                }}
              >
                Rekomendasi
              </button>
              <button
                type="button"
                className="text-left px-3 py-2.5 rounded-lg text-stone-700 hover:bg-stone-100 cursor-pointer"
                onClick={() => {
                  setDrawerOpen(false);
                  navigate('/loans');
                }}
              >
                Peminjaman & Reservasi
              </button>
              <div className="pt-2 mt-1 border-t border-stone-200">
                <button
                  type="button"
                  className="w-full text-center px-3 py-2.5 rounded-lg bg-[#2A1809] text-amber-50 font-semibold cursor-pointer"
                  onClick={() => {
                    setDrawerOpen(false);
                    navigate(staffUser ? (staffUser.role === 'admin' ? '/admin' : '/librarian') : '/login');
                  }}
                >
                  {staffUser ? 'Panel Pengelola' : 'Masuk / Panel Pengelola'}
                </button>
              </div>
            </nav>
          </aside>
        </div>
      )}

      <main className="flex-1 w-full max-w-none mx-0 px-0 flex flex-col">
        {activeRoute === '/' && (
          <BookshelfView
            books={books}
            loading={booksLoading}
            error={booksError}
            searchQuery={searchQuery}
            selectedGenre={selectedGenre}
            selectedLanguage={selectedLanguage}
            selectedLetter={selectedLetter}
            sortOrder={sortOrder}
            page={page}
            totalPages={totalPages}
            totalBooks={totalBooks}
            isReaderOpen={Boolean(activeBook)}
            showFilterBar={showFilterBar}
            onCloseFilterBar={() => setShowFilterBar(false)}
            onChangeSearch={(q) => {
              setSearchQuery(q);
              setPage(1);
            }}
            onSelectGenre={(g) => {
              setSelectedGenre(g);
              setPage(1);
            }}
            onSelectLanguage={(lang) => {
              setSelectedLanguage(lang);
              setPage(1);
            }}
            onSelectLetter={(l) => {
              setSelectedLetter(l);
              setPage(1);
            }}
            onChangeSort={(s) => {
              setSortOrder(s);
              setPage(1);
            }}
            onChangePage={(p) => setPage(p)}
            onOpenBook={(book) => {
              setActiveBook(book);
              navigate(`/read/${encodeURIComponent(book.id)}`);
            }}
            onResetFilters={() => {
              setSelectedGenre('Semua');
              setSelectedLanguage('Semua');
              setSelectedLetter('');
              setSearchQuery('');
              setSortOrder('featured');
              setPage(1);
            }}
            onOpenStaffPortal={() =>
              navigate(staffUser ? (staffUser.role === 'admin' ? '/admin' : '/librarian') : '/login')
            }
            onOpenLoans={() => navigate('/loans')}
          />
        )}

        {activeRoute === '/loans' && (
          <section className="w-full max-w-none mx-0 px-2 sm:px-4 py-6 space-y-6 flex-1" aria-label="Peminjaman dan Reservasi">
            <div className="bg-white/90 backdrop-blur-md border border-cyan-100 rounded-xl p-5 shadow-xs flex flex-wrap items-center justify-between gap-3">
              <div>
                <h1 className="text-base sm:text-lg font-bold text-stone-900">
                  Peminjaman & Reservasi Buku Fisik
                </h1>
                <p className="text-xs text-stone-600 mt-0.5">
                  Pantau ketersediaan eksemplar fisik, daftar peminjaman aktif, dan antrean reservasi perpustakaan.
                </p>
              </div>
              <button
                type="button"
                onClick={() => navigate(staffUser ? (staffUser.role === 'admin' ? '/admin' : '/librarian') : '/login')}
                className="px-4 py-2 text-xs font-semibold rounded-lg bg-[#2A1809] text-amber-50 hover:bg-[#1B0F05] cursor-pointer"
              >
                {staffUser ? 'Kelola di Panel Pengelola' : 'Masuk Petugas untuk Catat Peminjaman'}
              </button>
            </div>

            <div className="grid grid-cols-1 lg:grid-cols-3 gap-4 sm:gap-6">
              <div className="bg-white/90 backdrop-blur-md border border-cyan-100 rounded-xl p-5 shadow-xs">
                <h2 className="text-sm font-bold text-stone-900 mb-3">
                  Ketersediaan Buku Fisik ({physicalBooks.length})
                </h2>
                {physicalBooks.length === 0 ? (
                  <p className="text-xs text-stone-500">Belum ada inventaris buku fisik tercatat.</p>
                ) : (
                  <ul className="divide-y divide-stone-100 text-xs">
                    {physicalBooks.map((book) => (
                      <li key={book.id} className="py-2.5 flex items-center justify-between gap-2">
                        <div className="min-w-0">
                          <p className="font-semibold text-stone-900 truncate">{book.title}</p>
                          <p className="text-stone-500 truncate">{book.author} · Rak {book.shelfCode}</p>
                        </div>
                        <span className="font-mono font-semibold text-teal-800 shrink-0 tabular-nums">
                          {book.availableCopies}/{book.totalCopies}
                        </span>
                      </li>
                    ))}
                  </ul>
                )}
              </div>

              <div className="lg:col-span-2 space-y-6">
                <div className="bg-white/90 backdrop-blur-md border border-cyan-100 rounded-xl p-5 shadow-xs overflow-x-auto">
                  <h2 className="text-sm font-bold text-stone-900 mb-3">
                    Daftar Peminjaman ({loans.length})
                  </h2>
                  {loans.length === 0 ? (
                    <p className="text-xs text-stone-500">Belum ada transaksi peminjaman aktif.</p>
                  ) : (
                    <table className="w-full text-left text-xs">
                      <thead className="border-b border-stone-200 text-stone-500">
                        <tr>
                          <th className="py-2 pr-4">Peminjam</th>
                          <th className="py-2 pr-4">Judul Buku</th>
                          <th className="py-2 pr-4">Jatuh Tempo</th>
                          <th className="py-2">Status</th>
                        </tr>
                      </thead>
                      <tbody className="divide-y divide-stone-100">
                        {loans.map((loan) => (
                          <tr key={loan.id}>
                            <td className="py-2.5 pr-4 font-medium">{loan.userName}</td>
                            <td className="py-2.5 pr-4">{loan.bookTitle}</td>
                            <td className="py-2.5 pr-4 font-mono tabular-nums">{loan.dueDate}</td>
                            <td className="py-2.5 font-mono">{loan.status}</td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  )}
                </div>

                <div className="bg-white/90 backdrop-blur-md border border-cyan-100 rounded-xl p-5 shadow-xs">
                  <h2 className="text-sm font-bold text-stone-900 mb-3">
                    Antrean Reservasi Buku Fisik ({reservations.length})
                  </h2>
                  {reservations.length === 0 ? (
                    <p className="text-xs text-stone-500">Tidak ada antrean reservasi saat ini.</p>
                  ) : (
                    <ul className="divide-y divide-stone-100 text-xs">
                      {reservations.map((res) => (
                        <li key={res.id} className="py-2.5 flex items-center justify-between gap-2">
                          <span className="font-medium text-stone-800">{res.bookTitle} — {res.userName}</span>
                          <span className="font-mono text-stone-500">{res.status}</span>
                        </li>
                      ))}
                    </ul>
                  )}
                </div>
              </div>
            </div>
          </section>
        )}

        {isStaffStudioView && staffUser && (
          <LibraryManagementStudio
            staffUser={staffUser}
            stats={cmsStats}
            digitalBooks={adminBooks.length > 0 ? adminBooks : books}
            physicalBooks={physicalBooks}
            users={users}
            loans={loans}
            reservations={reservations}
            digitalLoading={adminLoading}
            onBackToLibrary={() => navigate('/')}
            onRefreshAll={handleRefreshAll}
            onOpenBook={(book) => {
              setActiveBook(book);
            }}
            onCreateDigitalBook={handleCreateDigitalBook}
            onUpdateDigitalBook={handleUpdateDigitalBook}
            onDeleteDigitalBook={handleDeleteDigitalBook}
            onCheckSingleHealth={handleCheckSingleBookHealth}
            onCheckAllHealth={handleCheckAllBookHealth}
            onScrapeBook={handleScrapeBook}
            onCreateLoan={handleCreateLoan}
            onReturnLoan={handleReturnLoan}
            onDeleteLoan={handleDeleteLoan}
            onCreateReservation={handleCreateReservation}
            onUpdateReservation={handleUpdateReservation}
            onCreatePhysicalBook={handleCreatePhysicalBook}
            onUpdatePhysicalBook={handleUpdatePhysicalBook}
            onDeletePhysicalBook={handleDeletePhysicalBook}
            onCreateUser={handleCreateUser}
            onDeleteUser={handleDeleteUser}
            onSyncLmsUsers={handleSyncLmsUsers}
            onFetchLmsEndpoint={handleFetchLmsEndpoint}
            onGenerateLmsKey={handleGenerateLmsKey}
            onResetSystem={handleResetSystem}
            onLogout={handleLogout}
          />
        )}

        {activeRoute === '/login' && (
          <LoginView
            intendedRoute={intendedRoute}
            currentUser={staffUser}
            onAuthSuccess={(token, user) => {
              setAuthToken(token);
              setStaffUser(user);
              const destination =
                intendedRoute === '/admin' && user.role !== 'admin' ? '/librarian' : intendedRoute;
              navigate(destination);
            }}
            onCancel={() => navigate('/')}
          />
        )}
      </main>

      {/* Bottom Full-Bleed Footer on Public Bookshelf */}
      {isPublicWoodView && !isReaderRoute && (
        <footer className="w-full max-w-none mx-0 px-0 pt-2 mt-auto">
          <div className="w-full rounded-none bg-[#FAF6EE]/95 backdrop-blur-sm border-t border-white/80 px-3 sm:px-6 py-3.5 flex flex-wrap items-center justify-between gap-3 text-xs text-stone-700 shadow-md">
            <span>© 2026 Pustaka Literasi. Semua Hak Dilindungi.</span>
            <div className="flex flex-wrap items-center gap-4 sm:gap-5 font-medium">
              <button
                type="button"
                onClick={() => scrollToSection('rak-koleksi')}
                className="hover:text-stone-950 cursor-pointer"
              >
                Koleksi
              </button>
              <button
                type="button"
                onClick={() => setShowFilterBar(true)}
                className="hover:text-stone-950 cursor-pointer"
              >
                Kategori
              </button>
              <button
                type="button"
                onClick={() => scrollToSection('rak-rekomendasi')}
                className="hover:text-stone-950 cursor-pointer"
              >
                Rekomendasi
              </button>
              <button
                type="button"
                onClick={() => navigate('/loans')}
                className="hover:text-stone-950 cursor-pointer"
              >
                Peminjaman & Reservasi
              </button>
              <button
                type="button"
                onClick={() => navigate(staffUser ? (staffUser.role === 'admin' ? '/admin' : '/librarian') : '/login')}
                className="hover:text-stone-950 cursor-pointer"
              >
                {staffUser ? 'Panel Pengelola' : 'Masuk'}
              </button>
            </div>
          </div>
        </footer>
      )}

      {(isReaderRoute || Boolean(activeBook)) && (
        <ReaderView
          book={resolvedReaderBook}
          bookId={readerBookId}
          isEmbed={isEmbedRoute}
          onClose={() => {
            setActiveBook(null);
            if (isReaderRoute) {
              navigate('/');
            }
          }}
        />
      )}
    </div>
  );
}
