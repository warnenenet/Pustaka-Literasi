import { useState, type FormEvent } from 'react';
import {
  Activity,
  AlertOctagon,
  AlertTriangle,
  ArrowLeft,
  ArrowRightLeft,
  BookMarked,
  BookOpen,
  CalendarCheck2,
  CheckCircle2,
  Clock,
  Edit2,
  ExternalLink,
  Eye,
  Globe,
  HelpCircle,
  KeyRound,
  LayoutDashboard,
  LogOut,
  Plus,
  RefreshCw,
  Search,
  ShieldCheck,
  Sparkles,
  Trash2,
  UserPlus,
  Users,
  X,
} from 'lucide-react';
import loansDeskWideScene from '../assets/images/loans_holo_desk_wide_1796825277226.jpg';
import {
  searchPhysicalBooksFuzzy,
  validateDoublePasswordInput,
  type CmsStats,
  type DigitalBook,
  type LibraryUser,
  type LoanRecord,
  type PhysicalBook,
  type ReservationRecord,
} from '../lib/libraryLogic';
import type { StaffUser } from './LoginView';
import { PustakaLogo } from './PustakaLogo';

export type CmsModuleTab =
  | 'overview'
  | 'digital'
  | 'circulation'
  | 'inventory'
  | 'members'
  | 'lms';

interface LibraryManagementStudioProps {
  staffUser: StaffUser;
  stats: CmsStats | null;
  digitalBooks: DigitalBook[];
  physicalBooks: PhysicalBook[];
  users: LibraryUser[];
  loans: LoanRecord[];
  reservations: ReservationRecord[];
  digitalLoading: boolean;
  onBackToLibrary: () => void;
  onRefreshAll: () => Promise<void>;
  onOpenBook: (book: DigitalBook) => void;
  // Digital E-Book Handlers
  onCreateDigitalBook: (payload: Partial<DigitalBook>) => Promise<string | null>;
  onUpdateDigitalBook: (id: string, payload: Partial<DigitalBook>) => Promise<string | null>;
  onDeleteDigitalBook: (id: string) => Promise<void>;
  onCheckSingleHealth: (id: string) => Promise<void>;
  onCheckAllHealth: () => Promise<{ checkedCount: number; validCount: number; brokenCount: number } | null>;
  onScrapeBook: (url: string, options?: { useDummy?: boolean }) => Promise<{ ok: boolean; message: string }>;
  // Circulation Handlers
  onCreateLoan: (payload: {
    userId: string;
    bookPhysicalId?: string;
    manualTitle?: string;
    manualIsbn?: string;
    manualAuthor?: string;
    durationDays: number;
  }) => Promise<string | null>;
  onReturnLoan: (loanId: string) => Promise<void>;
  onDeleteLoan: (loanId: string) => Promise<void>;
  // Reservation Handlers
  onCreateReservation: (payload: { userId: string; bookPhysicalId: string }) => Promise<string | null>;
  onUpdateReservation: (id: string, status: 'fulfilled' | 'cancelled') => Promise<void>;
  // Physical Inventory Handlers
  onCreatePhysicalBook: (payload: Partial<PhysicalBook>) => Promise<string | null>;
  onUpdatePhysicalBook: (id: string, payload: Partial<PhysicalBook>) => Promise<string | null>;
  onDeletePhysicalBook: (id: string) => Promise<string | null>;
  // Member Handlers
  onCreateUser: (payload: Partial<LibraryUser>) => Promise<string | null>;
  onDeleteUser: (id: string) => Promise<string | null>;
  // LMS & Admin System Handlers
  onSyncLmsUsers: (apiKey: string, institutionCode: string) => Promise<string>;
  onFetchLmsEndpoint: (apiKey: string, endpoint: 'loans' | 'books') => Promise<string>;
  onGenerateLmsKey?: () => Promise<string | null>;
  onResetSystem: (currentPassword: string, confirmPassword: string) => Promise<string | null>;
  onLogout: () => void;
}

function isSafeDisplayHref(raw?: string | null): string | null {
  if (!raw) return null;
  try {
    const u = new URL(raw);
    if (u.protocol === 'http:' || u.protocol === 'https:') return u.toString();
    return null;
  } catch {
    return null;
  }
}

export function LibraryManagementStudio({
  staffUser,
  stats,
  digitalBooks,
  physicalBooks,
  users,
  loans,
  reservations,
  digitalLoading,
  onBackToLibrary,
  onRefreshAll,
  onOpenBook,
  onCreateDigitalBook,
  onUpdateDigitalBook,
  onDeleteDigitalBook,
  onCheckSingleHealth,
  onCheckAllHealth,
  onScrapeBook,
  onCreateLoan,
  onReturnLoan,
  onDeleteLoan,
  onCreateReservation,
  onUpdateReservation,
  onCreatePhysicalBook,
  onUpdatePhysicalBook,
  onDeletePhysicalBook,
  onCreateUser,
  onDeleteUser,
  onSyncLmsUsers,
  onFetchLmsEndpoint,
  onGenerateLmsKey,
  onResetSystem,
  onLogout,
}: LibraryManagementStudioProps) {
  const [activeTab, setActiveTab] = useState<CmsModuleTab>('overview');

  // Digital E-Book filter & modal state
  const [digitalSearch, setDigitalSearch] = useState('');
  const [digitalGenre, setDigitalGenre] = useState('Semua');
  const [digitalLanguage, setDigitalLanguage] = useState('Semua');
  const [digitalStatusFilter, setDigitalStatusFilter] = useState<'all' | 'valid' | 'broken' | 'unchecked'>('all');
  const [digitalModalOpen, setDigitalModalOpen] = useState(false);
  const [editingDigitalBook, setEditingDigitalBook] = useState<DigitalBook | null>(null);
  const [digitalFormTitle, setDigitalFormTitle] = useState('');
  const [digitalFormAuthor, setDigitalFormAuthor] = useState('');
  const [digitalFormGenre, setDigitalFormGenre] = useState('Teknologi');
  const [digitalFormIsbn, setDigitalFormIsbn] = useState('');
  const [digitalFormPublisher, setDigitalFormPublisher] = useState('');
  const [digitalFormYear, setDigitalFormYear] = useState(2026);
  const [digitalFormLanguage, setDigitalFormLanguage] = useState('id');
  const [digitalFormCoverUrl, setDigitalFormCoverUrl] = useState('');
  const [digitalFormPdfUrl, setDigitalFormPdfUrl] = useState('');
  const [digitalFormSynopsis, setDigitalFormSynopsis] = useState('');
  const [digitalFormError, setDigitalFormError] = useState<string | null>(null);
  const [digitalFormSubmitting, setDigitalFormSubmitting] = useState(false);

  // Scraper inline bar inside digital tab
  const [scrapeUrl, setScrapeUrl] = useState(
    'https://buku.kemendikdasmen.go.id/katalog/buku-panduan-guru-dasar-dasar-teknik-konstruksi-kapal-untuk-smkmak-kelas-x',
  );
  const [scraping, setScraping] = useState(false);
  const [scrapeResult, setScrapeResult] = useState<{ ok: boolean; text: string } | null>(null);
  const [healthCheckingAll, setHealthCheckingAll] = useState(false);
  const [checkingSingleId, setCheckingSingleId] = useState<string | null>(null);
  const [healthFeedback, setHealthFeedback] = useState<string | null>(null);

  // Circulation state
  const [circulationMode, setCirculationMode] = useState<'table' | 'kiosk'>('table');
  const [loanSearch, setLoanSearch] = useState('');
  const [loanStatusFilter, setLoanStatusFilter] = useState<'all' | 'active' | 'overdue' | 'returned'>('all');
  const [loanUserId, setLoanUserId] = useState(users[0]?.id || '');
  const [loanBookTitle, setLoanBookTitle] = useState('');
  const [loanBookIsbn, setLoanBookIsbn] = useState('');
  const [loanBookAuthor, setLoanBookAuthor] = useState('');
  const [loanBookPhysicalId, setLoanBookPhysicalId] = useState('');
  const [loanDurationDays, setLoanDurationDays] = useState(7);
  const [loanSuggestions, setLoanSuggestions] = useState<PhysicalBook[]>([]);
  const [showLoanSuggestions, setShowLoanSuggestions] = useState(false);
  const [loanError, setLoanError] = useState<string | null>(null);
  const [loanSubmitting, setLoanSubmitting] = useState(false);

  // Reservation state
  const [resUserId, setResUserId] = useState(users[0]?.id || '');
  const [resBookId, setResBookId] = useState(physicalBooks[0]?.id || '');
  const [resError, setResError] = useState<string | null>(null);
  const [resSubmitting, setResSubmitting] = useState(false);

  // Physical Inventory state & modal
  const [inventorySearch, setInventorySearch] = useState('');
  const [physicalModalOpen, setPhysicalModalOpen] = useState(false);
  const [editingPhysicalBook, setEditingPhysicalBook] = useState<PhysicalBook | null>(null);
  const [phyFormTitle, setPhyFormTitle] = useState('');
  const [phyFormAuthor, setPhyFormAuthor] = useState('');
  const [phyFormGenre, setPhyFormGenre] = useState('Teknologi');
  const [phyFormIsbn, setPhyFormIsbn] = useState('');
  const [phyFormShelf, setPhyFormShelf] = useState('RAK-A1');
  const [phyFormTotal, setPhyFormTotal] = useState(3);
  const [phyFormAvail, setPhyFormAvail] = useState(3);
  const [phyFormError, setPhyFormError] = useState<string | null>(null);
  const [phyFormSubmitting, setPhyFormSubmitting] = useState(false);
  const [inventoryActionError, setInventoryActionError] = useState<string | null>(null);

  // Member Management state & modal
  const [memberSearch, setMemberSearch] = useState('');
  const [userModalOpen, setUserModalOpen] = useState(false);
  const [userFormName, setUserFormName] = useState('');
  const [userFormEmail, setUserFormEmail] = useState('');
  const [userFormLmsId, setUserFormLmsId] = useState('');
  const [userFormRole, setUserFormRole] = useState<'member' | 'librarian' | 'admin'>('member');
  const [userFormError, setUserFormError] = useState<string | null>(null);
  const [userFormSubmitting, setUserFormSubmitting] = useState(false);
  const [memberActionError, setMemberActionError] = useState<string | null>(null);

  // LMS Integration state
  const [lmsApiKey, setLmsApiKey] = useState('');
  const [lmsInstCode, setLmsInstCode] = useState('UNIV-ID-01');
  const [lmsTestResult, setLmsTestResult] = useState<string | null>(null);
  const [lmsSyncing, setLmsSyncing] = useState(false);
  const [selectedEmbedBookId, setSelectedEmbedBookId] = useState(digitalBooks[0]?.id || '');

  // Admin Double-Password System Reset Modal state
  const [resetModalOpen, setResetModalOpen] = useState(false);
  const [resetPassOne, setResetPassOne] = useState('');
  const [resetPassTwo, setResetPassTwo] = useState('');
  const [resetError, setResetError] = useState<string | null>(null);
  const [resetSubmitting, setResetSubmitting] = useState(false);
  const [resetNotice, setResetNotice] = useState<string | null>(null);

  async function handleResetSystemSubmit(e: FormEvent) {
    e.preventDefault();
    setResetError(null);
    const check = validateDoublePasswordInput(resetPassOne, resetPassTwo);
    if (!check.valid) {
      setResetError(check.error);
      return;
    }
    setResetSubmitting(true);
    const err = await onResetSystem(resetPassOne, resetPassTwo);
    setResetSubmitting(false);
    if (err) {
      setResetError(err);
      return;
    }
    setResetModalOpen(false);
    setResetPassOne('');
    setResetPassTwo('');
    setResetNotice('Seluruh data transaksi & katalog telah direset. Hanya akun Super Admin yang dipertahankan.');
    await onRefreshAll();
  }

  // Autocomplete physical book search for loan form
  function handleLoanBookQueryChange(text: string) {
    setLoanBookTitle(text);
    setLoanBookPhysicalId('');
    setShowLoanSuggestions(true);
    if (!text.trim()) {
      setLoanSuggestions(physicalBooks.slice(0, 6));
      return;
    }
    const hits = searchPhysicalBooksFuzzy(physicalBooks, text);
    setLoanSuggestions(hits);
  }

  // Handle open modal for new or editing digital book
  function handleOpenDigitalModal(book?: DigitalBook) {
    if (book) {
      setEditingDigitalBook(book);
      setDigitalFormTitle(book.title);
      setDigitalFormAuthor(book.author);
      setDigitalFormGenre(book.genre || 'Teknologi');
      setDigitalFormIsbn(book.isbn || '');
      setDigitalFormPublisher(book.publisher || '');
      setDigitalFormYear(book.publishedYear || 2026);
      setDigitalFormLanguage(book.language || 'id');
      setDigitalFormCoverUrl(book.coverUrl || '');
      setDigitalFormPdfUrl(book.pdfUrl || '');
      setDigitalFormSynopsis(book.synopsis || '');
    } else {
      setEditingDigitalBook(null);
      setDigitalFormTitle('');
      setDigitalFormAuthor('');
      setDigitalFormGenre('Teknologi');
      setDigitalFormIsbn('');
      setDigitalFormPublisher('');
      setDigitalFormYear(2026);
      setDigitalFormLanguage('id');
      setDigitalFormCoverUrl('');
      setDigitalFormPdfUrl('');
      setDigitalFormSynopsis('');
    }
    setDigitalFormError(null);
    setDigitalModalOpen(true);
  }

  async function handleDigitalFormSubmit(e: FormEvent) {
    e.preventDefault();
    setDigitalFormError(null);
    if (!digitalFormTitle.trim() || !digitalFormAuthor.trim()) {
      setDigitalFormError('Judul dan nama penulis wajib diisi.');
      return;
    }
    setDigitalFormSubmitting(true);
    const payload: Partial<DigitalBook> = {
      title: digitalFormTitle.trim(),
      author: digitalFormAuthor.trim(),
      genre: digitalFormGenre,
      isbn: digitalFormIsbn.trim() || undefined,
      publisher: digitalFormPublisher.trim() || undefined,
      publishedYear: digitalFormYear,
      language: digitalFormLanguage,
      coverUrl: digitalFormCoverUrl.trim() || null,
      pdfUrl: digitalFormPdfUrl.trim() || null,
      synopsis: digitalFormSynopsis.trim() || undefined,
    };

    let err: string | null = null;
    if (editingDigitalBook) {
      err = await onUpdateDigitalBook(editingDigitalBook.id, payload);
    } else {
      err = await onCreateDigitalBook(payload);
    }
    setDigitalFormSubmitting(false);

    if (err) {
      setDigitalFormError(err);
    } else {
      setDigitalModalOpen(false);
      await onRefreshAll();
    }
  }

  // Handle open modal for physical book
  function handleOpenPhysicalModal(book?: PhysicalBook) {
    if (book) {
      setEditingPhysicalBook(book);
      setPhyFormTitle(book.title);
      setPhyFormAuthor(book.author);
      setPhyFormGenre(book.genre || 'Teknologi');
      setPhyFormIsbn(book.isbn !== '-' ? book.isbn : '');
      setPhyFormShelf(book.shelfCode || 'RAK-A1');
      setPhyFormTotal(book.totalCopies);
      setPhyFormAvail(book.availableCopies);
    } else {
      setEditingPhysicalBook(null);
      setPhyFormTitle('');
      setPhyFormAuthor('');
      setPhyFormGenre('Teknologi');
      setPhyFormIsbn('');
      setPhyFormShelf('RAK-A1');
      setPhyFormTotal(3);
      setPhyFormAvail(3);
    }
    setPhyFormError(null);
    setPhysicalModalOpen(true);
  }

  async function handlePhysicalFormSubmit(e: FormEvent) {
    e.preventDefault();
    setPhyFormError(null);
    if (!phyFormTitle.trim() || !phyFormAuthor.trim()) {
      setPhyFormError('Judul dan penulis buku fisik wajib diisi.');
      return;
    }
    setPhyFormSubmitting(true);
    const payload: Partial<PhysicalBook> = {
      title: phyFormTitle.trim(),
      author: phyFormAuthor.trim(),
      genre: phyFormGenre,
      isbn: phyFormIsbn.trim() || '-',
      shelfCode: phyFormShelf.trim().toUpperCase(),
      totalCopies: Math.max(1, Number(phyFormTotal) || 1),
      availableCopies: Math.min(
        Math.max(0, Number(phyFormAvail) || 0),
        Math.max(1, Number(phyFormTotal) || 1),
      ),
    };

    let err: string | null = null;
    if (editingPhysicalBook) {
      err = await onUpdatePhysicalBook(editingPhysicalBook.id, payload);
    } else {
      err = await onCreatePhysicalBook(payload);
    }
    setPhyFormSubmitting(false);

    if (err) {
      setPhyFormError(err);
    } else {
      setPhysicalModalOpen(false);
      await onRefreshAll();
    }
  }

  // Member modal submit
  async function handleUserFormSubmit(e: FormEvent) {
    e.preventDefault();
    setUserFormError(null);
    if (!userFormName.trim() || !userFormEmail.trim() || !userFormEmail.includes('@')) {
      setUserFormError('Nama lengkap dan alamat email yang valid wajib diisi.');
      return;
    }
    setUserFormSubmitting(true);
    const err = await onCreateUser({
      fullName: userFormName.trim(),
      email: userFormEmail.trim().toLowerCase(),
      externalLmsId: userFormLmsId.trim() || undefined,
      role: userFormRole,
    });
    setUserFormSubmitting(false);
    if (err) {
      setUserFormError(err);
    } else {
      setUserModalOpen(false);
      setUserFormName('');
      setUserFormEmail('');
      setUserFormLmsId('');
      await onRefreshAll();
    }
  }

  // Quick Loan submit
  async function handleCreateLoanSubmit(e: FormEvent) {
    e.preventDefault();
    setLoanError(null);
    const chosenUser = loanUserId || users[0]?.id || '';
    if (!chosenUser) {
      setLoanError('Pilih anggota peminjam terlebih dahulu.');
      return;
    }
    if (!loanBookPhysicalId && !loanBookTitle.trim() && !loanBookIsbn.trim()) {
      setLoanError('Ketik judul buku fisik atau ISBN untuk mencatat peminjaman.');
      return;
    }
    setLoanSubmitting(true);
    const err = await onCreateLoan({
      userId: chosenUser,
      bookPhysicalId: loanBookPhysicalId || undefined,
      manualTitle: loanBookTitle.trim() || undefined,
      manualIsbn: loanBookIsbn.trim() || undefined,
      manualAuthor: loanBookAuthor.trim() || undefined,
      durationDays: loanDurationDays,
    });
    setLoanSubmitting(false);
    if (err) {
      setLoanError(err);
    } else {
      setLoanBookTitle('');
      setLoanBookIsbn('');
      setLoanBookAuthor('');
      setLoanBookPhysicalId('');
      setShowLoanSuggestions(false);
      await onRefreshAll();
    }
  }

  // Reservation submit
  async function handleReservationSubmit(e: FormEvent) {
    e.preventDefault();
    setResError(null);
    const chosenUser = resUserId || users[0]?.id || '';
    const chosenBook = resBookId || physicalBooks[0]?.id || '';
    if (!chosenUser || !chosenBook) {
      setResError('Pilih anggota dan judul buku fisik untuk reservasi.');
      return;
    }
    setResSubmitting(true);
    const err = await onCreateReservation({ userId: chosenUser, bookPhysicalId: chosenBook });
    setResSubmitting(false);
    if (err) {
      setResError(err);
    } else {
      await onRefreshAll();
    }
  }

  // Bulk health check
  async function handleBulkHealthCheck() {
    setHealthCheckingAll(true);
    setHealthFeedback(null);
    const res = await onCheckAllHealth();
    setHealthCheckingAll(false);
    if (res) {
      setHealthFeedback(
        `Pemeriksaan selesai: ${res.checkedCount} tautan PDF diperiksa (${res.validCount} tautan aktif, ${res.brokenCount} tautan mati).`,
      );
    }
  }

  async function handleRowHealthCheck(bookId: string) {
    setCheckingSingleId(bookId);
    await onCheckSingleHealth(bookId);
    setCheckingSingleId(null);
  }

  // Scraper submit
  async function handleScrapeSubmit(e: FormEvent) {
    e.preventDefault();
    if (!scrapeUrl.trim()) return;
    setScraping(true);
    setScrapeResult(null);
    const res = await onScrapeBook(scrapeUrl.trim());
    setScraping(false);
    setScrapeResult({ ok: res.ok, text: res.message });
    if (res.ok) {
      await onRefreshAll();
    }
  }

  async function handleDummyScrape() {
    const target = 'https://buku.kemendikdasmen.go.id/katalog/';
    setScrapeUrl(target);
    setScraping(true);
    setScrapeResult(null);
    const res = await onScrapeBook(target, { useDummy: true });
    setScraping(false);
    setScrapeResult({ ok: res.ok, text: res.message });
    if (res.ok) {
      await onRefreshAll();
    }
  }

  // Filtered digital books
  const filteredDigitalBooks = digitalBooks.filter((book) => {
    if (digitalSearch.trim()) {
      const q = digitalSearch.toLowerCase();
      const match =
        book.title.toLowerCase().includes(q) ||
        book.author.toLowerCase().includes(q) ||
        (book.isbn && book.isbn.toLowerCase().includes(q));
      if (!match) return false;
    }
    if (digitalGenre !== 'Semua' && book.genre !== digitalGenre) return false;
    if (digitalLanguage !== 'Semua' && (book.language || 'id') !== digitalLanguage) return false;
    if (digitalStatusFilter === 'valid' && book.isLinkValid !== true) return false;
    if (digitalStatusFilter === 'broken' && book.isLinkValid !== false) return false;
    if (digitalStatusFilter === 'unchecked' && book.isLinkValid !== null && book.isLinkValid !== undefined) {
      return false;
    }
    return true;
  });

  // Filtered loans
  const filteredLoans = loans.filter((loan) => {
    if (loanSearch.trim()) {
      const q = loanSearch.toLowerCase();
      const match = loan.bookTitle.toLowerCase().includes(q) || loan.userName.toLowerCase().includes(q);
      if (!match) return false;
    }
    if (loanStatusFilter !== 'all' && loan.status !== loanStatusFilter) return false;
    return true;
  });

  // Filtered physical books
  const filteredPhysicalBooks = physicalBooks.filter((book) => {
    if (inventorySearch.trim()) {
      const q = inventorySearch.toLowerCase();
      return (
        book.title.toLowerCase().includes(q) ||
        book.author.toLowerCase().includes(q) ||
        book.shelfCode.toLowerCase().includes(q) ||
        (book.isbn && book.isbn.toLowerCase().includes(q))
      );
    }
    return true;
  });

  // Filtered users
  const filteredUsers = users.filter((u) => {
    if (memberSearch.trim()) {
      const q = memberSearch.toLowerCase();
      return (
        u.fullName.toLowerCase().includes(q) ||
        u.email.toLowerCase().includes(q) ||
        (u.externalLmsId && u.externalLmsId.toLowerCase().includes(q))
      );
    }
    return true;
  });

  return (
    <div className="min-h-[100dvh] w-full bg-stone-50 text-stone-900 pb-12 flex flex-col" data-testid="library-cms-studio">
      {/* Single Unified Staff Studio Header (no double stacked header) */}
      <header className="bg-white border-b border-stone-200 sticky top-0 z-30 shadow-2xs w-full max-w-none mx-0 px-0">
        <div className="w-full max-w-none mx-0 px-2 sm:px-4">
          <div className="py-3.5 flex flex-col sm:flex-row sm:items-center sm:justify-between gap-3">
            <div className="flex items-center gap-3 min-w-0">
              <button
                type="button"
                onClick={onBackToLibrary}
                className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold rounded-lg border border-stone-200 bg-stone-50 hover:bg-stone-100 text-stone-800 shrink-0 cursor-pointer"
              >
                <ArrowLeft className="w-3.5 h-3.5" />
                <span>Rak Buku</span>
              </button>
              <PustakaLogo variant="badge" className="w-9 h-9 shrink-0 hidden sm:block" />
              <div className="min-w-0">
                <div className="flex items-center gap-2">
                  <h1 className="text-base font-bold text-stone-900 tracking-tight truncate">
                    Pustaka Literasi · Panel Pengelola
                  </h1>
                  <span className="inline-flex items-center gap-1 px-2 py-0.5 text-[11px] font-mono font-semibold rounded bg-stone-100 text-stone-700 border border-stone-200 shrink-0">
                    <ShieldCheck className="w-3.5 h-3.5 text-teal-700" />
                    <span>{staffUser.role === 'admin' ? 'ADMIN' : 'PUSTAKAWAN'}</span>
                  </span>
                </div>
                <p className="text-xs text-stone-500 mt-0.5 truncate">
                  Semua manajemen e-book, peminjaman, reservasi, inventaris fisik, anggota & API LMS dalam satu panel.
                </p>
              </div>
            </div>

            <div className="flex items-center gap-2 self-end sm:self-auto shrink-0">
              {staffUser.role === 'admin' && (
                <button
                  type="button"
                  data-testid="reset-system-btn"
                  onClick={() => {
                    setResetPassOne('');
                    setResetPassTwo('');
                    setResetError(null);
                    setResetModalOpen(true);
                  }}
                  className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-bold rounded-lg bg-rose-600 hover:bg-rose-700 text-white shadow-xs cursor-pointer"
                >
                  <AlertOctagon className="w-3.5 h-3.5" />
                  <span>Reset Seluruh Data</span>
                </button>
              )}

              <button
                type="button"
                onClick={() => void onRefreshAll()}
                title="Segarkan data seluruh sistem"
                className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold rounded-lg border border-stone-300 bg-white hover:bg-stone-50 text-stone-800 cursor-pointer"
              >
                <RefreshCw className="w-3.5 h-3.5" />
                <span className="hidden sm:inline">Segarkan</span>
              </button>

              <button
                type="button"
                onClick={onLogout}
                className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold rounded-lg border border-rose-200 bg-rose-50 hover:bg-rose-100 text-rose-800 cursor-pointer"
              >
                <LogOut className="w-3.5 h-3.5" />
                <span>Keluar</span>
              </button>
            </div>
          </div>

          {/* Unified 6-Module Navigation Tabs */}
          <nav
            className="flex items-center gap-1 overflow-x-auto no-scrollbar border-t border-stone-100 pt-1 pb-2"
            aria-label="Modul Pengelola Perpustakaan"
          >
            <button
              type="button"
              onClick={() => setActiveTab('overview')}
              className={`inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold rounded-lg transition-colors whitespace-nowrap cursor-pointer ${
                activeTab === 'overview'
                  ? 'bg-stone-900 text-white shadow-xs'
                  : 'text-stone-600 hover:bg-stone-100'
              }`}
            >
              <LayoutDashboard className="w-3.5 h-3.5" />
              <span>Ikhtisar</span>
            </button>

            <button
              type="button"
              onClick={() => setActiveTab('digital')}
              className={`inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold rounded-lg transition-colors whitespace-nowrap cursor-pointer ${
                activeTab === 'digital'
                  ? 'bg-stone-900 text-white shadow-xs'
                  : 'text-stone-600 hover:bg-stone-100'
              }`}
            >
              <BookOpen className="w-3.5 h-3.5" />
              <span>Katalog E-Book</span>
              <span className="text-[10px] px-1.5 py-0.2 rounded-full bg-stone-200 text-stone-800 tabular-nums">
                {digitalBooks.length}
              </span>
            </button>

            <button
              type="button"
              onClick={() => setActiveTab('circulation')}
              className={`inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold rounded-lg transition-colors whitespace-nowrap cursor-pointer ${
                activeTab === 'circulation'
                  ? 'bg-teal-800 text-white shadow-xs'
                  : 'text-stone-600 hover:bg-stone-100'
              }`}
            >
              <ArrowRightLeft className="w-3.5 h-3.5" />
              <span>Sirkulasi & Reservasi</span>
              {(stats?.activeLoans || reservations.length) ? (
                <span className="text-[10px] px-1.5 py-0.2 rounded-full bg-teal-100 text-teal-800 font-bold tabular-nums">
                  {(stats?.activeLoans ?? 0) + reservations.filter((r) => r.status === 'pending').length}
                </span>
              ) : null}
            </button>

            <button
              type="button"
              onClick={() => setActiveTab('inventory')}
              className={`inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold rounded-lg transition-colors whitespace-nowrap cursor-pointer ${
                activeTab === 'inventory'
                  ? 'bg-stone-900 text-white shadow-xs'
                  : 'text-stone-600 hover:bg-stone-100'
              }`}
            >
              <BookMarked className="w-3.5 h-3.5" />
              <span>Buku Fisik</span>
              <span className="text-[10px] px-1.5 py-0.2 rounded-full bg-stone-200 text-stone-800 tabular-nums">
                {physicalBooks.length}
              </span>
            </button>

            <button
              type="button"
              onClick={() => setActiveTab('members')}
              className={`inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold rounded-lg transition-colors whitespace-nowrap cursor-pointer ${
                activeTab === 'members'
                  ? 'bg-stone-900 text-white shadow-xs'
                  : 'text-stone-600 hover:bg-stone-100'
              }`}
            >
              <Users className="w-3.5 h-3.5" />
              <span>Anggota</span>
              <span className="text-[10px] px-1.5 py-0.2 rounded-full bg-stone-200 text-stone-800 tabular-nums">
                {users.length}
              </span>
            </button>

            <button
              type="button"
              onClick={() => setActiveTab('lms')}
              className={`inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold rounded-lg transition-colors whitespace-nowrap cursor-pointer ${
                activeTab === 'lms'
                  ? 'bg-stone-900 text-white shadow-xs'
                  : 'text-stone-600 hover:bg-stone-100'
              }`}
            >
              <KeyRound className="w-3.5 h-3.5" />
              <span>Integrasi LMS</span>
            </button>
          </nav>
        </div>
      </header>

      {/* Main CMS Viewport */}
      <main className="w-full max-w-none mx-0 flex-1 px-2 sm:px-4 pt-6">
        {resetNotice && (
          <div
            role="status"
            data-testid="reset-success-banner"
            className="mb-5 flex items-center justify-between gap-3 rounded-xl border border-emerald-200 bg-emerald-50 px-4 py-3 text-xs font-medium text-emerald-900"
          >
            <div className="flex items-center gap-2">
              <CheckCircle2 className="w-4 h-4 text-emerald-700 shrink-0" />
              <span>{resetNotice}</span>
            </div>
            <button
              type="button"
              onClick={() => setResetNotice(null)}
              className="text-emerald-700 hover:text-emerald-950 cursor-pointer"
              aria-label="Tutup pemberitahuan reset"
            >
              <X className="w-4 h-4" />
            </button>
          </div>
        )}

        {/* ======================= TAB 1: OVERVIEW ======================= */}
        {activeTab === 'overview' && (
          <div className="space-y-6">
            {/* KPI Cards Grid */}
            <div className="grid grid-cols-2 md:grid-cols-3 lg:grid-cols-6 gap-3.5">
              <div className="bg-white border border-stone-200 rounded-xl p-4 shadow-2xs">
                <p className="text-[11px] font-semibold text-stone-500 uppercase tracking-wide">
                  E-Book Digital
                </p>
                <p className="text-2xl font-bold font-mono text-stone-900 mt-1 tabular-nums">
                  {stats?.totalDigitalBooks ?? digitalBooks.length}
                </p>
                <p className="text-[11px] text-stone-500 mt-1 flex items-center gap-1">
                  <span className="text-emerald-700 font-semibold">{stats?.validPdfLinks ?? 0} aktif</span>
                  <span>·</span>
                  <span className="text-rose-700">{stats?.brokenPdfLinks ?? 0} mati</span>
                </p>
              </div>

              <div className="bg-white border border-stone-200 rounded-xl p-4 shadow-2xs">
                <p className="text-[11px] font-semibold text-stone-500 uppercase tracking-wide">
                  Koleksi Buku Fisik
                </p>
                <p className="text-2xl font-bold font-mono text-stone-900 mt-1 tabular-nums">
                  {stats?.totalPhysicalBooks ?? physicalBooks.length}
                </p>
                <p className="text-[11px] text-stone-500 mt-1">
                  Stok {stats?.availablePhysicalStock ?? 0}/{stats?.totalPhysicalStock ?? 0}
                </p>
              </div>

              <div className="bg-white border border-stone-200 rounded-xl p-4 shadow-2xs">
                <p className="text-[11px] font-semibold text-stone-500 uppercase tracking-wide">
                  Peminjaman Aktif
                </p>
                <p className="text-2xl font-bold font-mono text-teal-800 mt-1 tabular-nums">
                  {stats?.activeLoans ?? 0}
                </p>
                <p className="text-[11px] text-stone-500 mt-1">
                  {stats?.overdueLoans ? (
                    <span className="text-rose-700 font-semibold">
                      {stats.overdueLoans} lewat tempo
                    </span>
                  ) : (
                    'Semua tepat waktu'
                  )}
                </p>
              </div>

              <div className="bg-white border border-stone-200 rounded-xl p-4 shadow-2xs">
                <p className="text-[11px] font-semibold text-stone-500 uppercase tracking-wide">
                  Antrean Reservasi
                </p>
                <p className="text-2xl font-bold font-mono text-stone-900 mt-1 tabular-nums">
                  {stats?.pendingReservations ?? reservations.length}
                </p>
                <p className="text-[11px] text-stone-500 mt-1">Siap diproses</p>
              </div>

              <div className="bg-white border border-stone-200 rounded-xl p-4 shadow-2xs">
                <p className="text-[11px] font-semibold text-stone-500 uppercase tracking-wide">
                  Anggota Perpustakaan
                </p>
                <p className="text-2xl font-bold font-mono text-stone-900 mt-1 tabular-nums">
                  {stats?.totalMembers ?? users.length}
                </p>
                <p className="text-[11px] text-stone-500 mt-1">Siswa, guru & staf</p>
              </div>

              <div className="bg-white border border-stone-200 rounded-xl p-4 shadow-2xs">
                <p className="text-[11px] font-semibold text-stone-500 uppercase tracking-wide">
                  API & LMS
                </p>
                <p className="text-2xl font-bold font-mono text-emerald-700 mt-1">Ready</p>
                <p className="text-[11px] text-stone-500 mt-1">X-API-Key aktif</p>
              </div>
            </div>

            {/* Quick Actions Panel */}
            <div className="bg-white border border-stone-200 rounded-2xl p-5 shadow-xs">
              <h2 className="text-sm font-bold text-stone-900 mb-3">Tindakan Cepat Pustakawan</h2>
              <div className="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-5 gap-3">
                <button
                  type="button"
                  onClick={() => setActiveTab('circulation')}
                  className="flex flex-col items-center justify-center p-3.5 rounded-xl border border-teal-200 bg-teal-50/70 hover:bg-teal-100 text-teal-900 transition-colors cursor-pointer text-center"
                >
                  <ArrowRightLeft className="w-5 h-5 mb-1.5 text-teal-700" />
                  <span className="text-xs font-bold">Catat Peminjaman</span>
                  <span className="text-[10px] text-teal-700 mt-0.5">Input manual & autocomplete</span>
                </button>

                <button
                  type="button"
                  onClick={() => handleOpenDigitalModal()}
                  className="flex flex-col items-center justify-center p-3.5 rounded-xl border border-stone-200 bg-stone-50 hover:bg-stone-100 text-stone-900 transition-colors cursor-pointer text-center"
                >
                  <Plus className="w-5 h-5 mb-1.5 text-[#E07A2B]" />
                  <span className="text-xs font-bold">Tambah E-Book Manual</span>
                  <span className="text-[10px] text-stone-500 mt-0.5">Input data tanpa scraping</span>
                </button>

                <button
                  type="button"
                  onClick={() => handleOpenPhysicalModal()}
                  className="flex flex-col items-center justify-center p-3.5 rounded-xl border border-stone-200 bg-stone-50 hover:bg-stone-100 text-stone-900 transition-colors cursor-pointer text-center"
                >
                  <BookMarked className="w-5 h-5 mb-1.5 text-stone-700" />
                  <span className="text-xs font-bold">Tambah Buku Fisik</span>
                  <span className="text-[10px] text-stone-500 mt-0.5">Atur stok & kode rak</span>
                </button>

                <button
                  type="button"
                  onClick={() => setUserModalOpen(true)}
                  className="flex flex-col items-center justify-center p-3.5 rounded-xl border border-stone-200 bg-stone-50 hover:bg-stone-100 text-stone-900 transition-colors cursor-pointer text-center"
                >
                  <UserPlus className="w-5 h-5 mb-1.5 text-stone-700" />
                  <span className="text-xs font-bold">Daftarkan Anggota</span>
                  <span className="text-[10px] text-stone-500 mt-0.5">Tambah siswa / guru</span>
                </button>

                <button
                  type="button"
                  disabled={healthCheckingAll}
                  onClick={handleBulkHealthCheck}
                  className="flex flex-col items-center justify-center p-3.5 rounded-xl border border-stone-200 bg-stone-50 hover:bg-stone-100 text-stone-900 transition-colors cursor-pointer text-center disabled:opacity-50"
                >
                  <Activity className="w-5 h-5 mb-1.5 text-teal-700" />
                  <span className="text-xs font-bold">
                    {healthCheckingAll ? 'Memeriksa...' : 'Health Check PDF'}
                  </span>
                  <span className="text-[10px] text-stone-500 mt-0.5">Verifikasi tautan aktif</span>
                </button>
              </div>
            </div>

            {/* Overview Recent Tables Split */}
            <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
              {/* Active Circulation Snapshot */}
              <div className="bg-white border border-stone-200 rounded-2xl p-5 shadow-xs">
                <div className="flex items-center justify-between mb-3">
                  <h3 className="text-sm font-bold text-stone-900">Sirkulasi Terbaru</h3>
                  <button
                    type="button"
                    onClick={() => setActiveTab('circulation')}
                    className="text-xs font-semibold text-teal-800 hover:underline cursor-pointer"
                  >
                    Buka Sirkulasi Penuh &rarr;
                  </button>
                </div>
                <div className="divide-y divide-stone-100">
                  {loans.slice(0, 5).map((loan) => (
                    <div key={loan.id} className="py-2.5 flex items-center justify-between gap-2 text-xs">
                      <div className="min-w-0">
                        <p className="font-bold text-stone-900 truncate">{loan.bookTitle}</p>
                        <p className="text-[11px] text-stone-500">
                          {loan.userName} · Jatuh Tempo{' '}
                          <span className="font-mono tabular-nums">{loan.dueDate}</span>
                        </p>
                      </div>
                      <span className="text-[11px] font-semibold shrink-0">
                        {loan.status === 'returned' ? (
                          <span className="text-emerald-700">Dikembalikan</span>
                        ) : loan.status === 'overdue' ? (
                          <span className="text-rose-700">Terlambat</span>
                        ) : (
                          <span className="text-teal-700">Aktif</span>
                        )}
                      </span>
                    </div>
                  ))}
                </div>
              </div>

              {/* Digital E-Book Status Snapshot */}
              <div className="bg-white border border-stone-200 rounded-2xl p-5 shadow-xs">
                <div className="flex items-center justify-between mb-3">
                  <h3 className="text-sm font-bold text-stone-900">Status Dokumen PDF E-Book</h3>
                  <button
                    type="button"
                    onClick={() => setActiveTab('digital')}
                    className="text-xs font-semibold text-teal-800 hover:underline cursor-pointer"
                  >
                    Buka Katalog E-Book &rarr;
                  </button>
                </div>
                <div className="divide-y divide-stone-100">
                  {digitalBooks.slice(0, 5).map((book) => (
                    <div key={book.id} className="py-2.5 flex items-center justify-between gap-2 text-xs">
                      <div className="min-w-0">
                        <p className="font-bold text-stone-900 truncate">{book.title}</p>
                        <p className="text-[11px] text-stone-500">
                          {book.author} · {book.genre}
                        </p>
                      </div>
                      <div className="flex items-center gap-1.5 shrink-0">
                        {book.isLinkValid === true ? (
                          <span className="text-[11px] font-semibold text-emerald-700">Link Aktif</span>
                        ) : book.isLinkValid === false ? (
                          <span className="text-[11px] font-bold text-rose-700">Link Mati</span>
                        ) : (
                          <span className="text-[11px] text-stone-400">Belum Dicek</span>
                        )}
                      </div>
                    </div>
                  ))}
                </div>
              </div>
            </div>
          </div>
        )}

        {/* ======================= TAB 2: DIGITAL E-BOOK CMS ======================= */}
        {activeTab === 'digital' && (
          <div className="space-y-5">
            {/* Toolbar & Filters */}
            <div className="bg-white border border-stone-200 rounded-2xl p-4 shadow-xs flex flex-col gap-3">
              <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-3">
                <div className="flex flex-wrap items-center gap-2 flex-1 min-w-0">
                  <div className="relative flex-1 min-w-[200px]">
                    <Search className="w-4 h-4 text-stone-400 absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none" />
                    <input
                      type="search"
                      placeholder="Cari judul, penulis, ISBN..."
                      value={digitalSearch}
                      onChange={(e) => setDigitalSearch(e.target.value)}
                      className="w-full pl-9 pr-3 py-1.5 text-xs bg-stone-50 border border-stone-300 rounded-lg focus:outline-none focus-visible:ring-2 focus-visible:ring-teal-700"
                    />
                  </div>

                  <select
                    value={digitalGenre}
                    onChange={(e) => setDigitalGenre(e.target.value)}
                    className="px-2.5 py-1.5 text-xs bg-white border border-stone-300 rounded-lg"
                  >
                    <option value="Semua">Semua Genre</option>
                    <option value="Teknologi">Teknologi</option>
                    <option value="Sains">Sains</option>
                    <option value="Sejarah">Sejarah</option>
                    <option value="Fiksi">Fiksi</option>
                    <option value="Sastra">Sastra</option>
                  </select>

                  <select
                    value={digitalLanguage}
                    onChange={(e) => setDigitalLanguage(e.target.value)}
                    className="px-2.5 py-1.5 text-xs bg-white border border-stone-300 rounded-lg"
                  >
                    <option value="Semua">Semua Bahasa</option>
                    <option value="id">Indonesia (ID)</option>
                    <option value="en">Inggris (EN)</option>
                  </select>

                  <select
                    value={digitalStatusFilter}
                    onChange={(e) => setDigitalStatusFilter(e.target.value as any)}
                    className="px-2.5 py-1.5 text-xs bg-white border border-stone-300 rounded-lg"
                  >
                    <option value="all">Semua Status Link</option>
                    <option value="valid">Link Aktif</option>
                    <option value="broken">Link Mati</option>
                    <option value="unchecked">Belum Dicek</option>
                  </select>
                </div>

                <div className="flex items-center gap-2 shrink-0">
                  <button
                    type="button"
                    onClick={() => handleOpenDigitalModal()}
                    className="inline-flex items-center gap-1.5 px-3.5 py-2 text-xs font-bold rounded-lg bg-[#E07A2B] hover:bg-[#c8671e] text-white shadow-xs cursor-pointer"
                  >
                    <Plus className="w-3.5 h-3.5" />
                    <span>Tambah E-Book Manual</span>
                  </button>

                  <button
                    type="button"
                    disabled={healthCheckingAll}
                    onClick={handleBulkHealthCheck}
                    className="inline-flex items-center gap-1.5 px-3.5 py-2 text-xs font-bold rounded-lg bg-stone-900 hover:bg-stone-800 text-white shadow-xs disabled:opacity-50 cursor-pointer"
                  >
                    <Activity className="w-3.5 h-3.5" />
                    <span>{healthCheckingAll ? 'Mengecek...' : 'Health Check Semua'}</span>
                  </button>
                </div>
              </div>

              {/* Integrated Quick Scraper */}
              <form
                onSubmit={handleScrapeSubmit}
                className="pt-3 border-t border-stone-100 flex flex-col md:flex-row md:items-center gap-2.5"
              >
                <div className="flex items-center gap-2 text-xs font-semibold text-stone-700 whitespace-nowrap">
                  <Globe className="w-3.5 h-3.5 text-[#E07A2B]" />
                  <span>Impor Cepat SIBI / URL:</span>
                </div>
                <input
                  type="url"
                  value={scrapeUrl}
                  onChange={(e) => setScrapeUrl(e.target.value)}
                  placeholder="https://buku.kemendikdasmen.go.id/katalog/..."
                  className="flex-1 min-w-[200px] px-3 py-1.5 text-xs font-mono bg-stone-50 border border-stone-300 rounded-lg"
                />
                <button
                  type="button"
                  onClick={() => setScrapeUrl('https://buku.kemendikdasmen.go.id/katalog/')}
                  className="px-2.5 py-1.5 text-[11px] font-medium bg-stone-100 hover:bg-stone-200 text-stone-700 rounded-lg cursor-pointer"
                >
                  Katalog SIBI
                </button>
                <button
                  type="button"
                  disabled={scraping}
                  onClick={handleDummyScrape}
                  className="px-3 py-1.5 text-xs font-semibold bg-amber-50 hover:bg-amber-100 text-amber-900 border border-amber-200 rounded-lg disabled:opacity-50 cursor-pointer whitespace-nowrap"
                >
                  Dummy Scrape SIBI
                </button>
                <button
                  type="submit"
                  disabled={scraping}
                  className="px-3.5 py-1.5 text-xs font-bold bg-teal-800 hover:bg-teal-900 text-white rounded-lg disabled:opacity-50 cursor-pointer"
                >
                  {scraping ? 'Mengekstrak...' : 'Scrape & Indeks'}
                </button>
              </form>

              {scrapeResult && (
                <p
                  className={`text-xs px-3 py-2 rounded-lg border ${
                    scrapeResult.ok
                      ? 'bg-emerald-50 border-emerald-200 text-emerald-900'
                      : 'bg-rose-50 border-rose-200 text-rose-900'
                  }`}
                >
                  {scrapeResult.text}
                </p>
              )}
              {healthFeedback && (
                <p className="text-xs px-3 py-2 rounded-lg bg-teal-50 border border-teal-200 text-teal-900">
                  {healthFeedback}
                </p>
              )}
            </div>

            {/* E-Book Table */}
            <div className="bg-white border border-stone-200 rounded-2xl shadow-xs overflow-hidden">
              <div className="overflow-x-auto">
                <table className="w-full text-left text-xs" data-testid="cms-digital-books-table">
                  <thead className="bg-stone-50 border-b border-stone-200 text-stone-600">
                    <tr>
                      <th className="py-3 px-4 font-semibold whitespace-nowrap">Cover</th>
                      <th className="py-3 px-4 font-semibold whitespace-nowrap">Judul & Penulis</th>
                      <th className="py-3 px-4 font-semibold whitespace-nowrap">Bahasa</th>
                      <th className="py-3 px-4 font-semibold whitespace-nowrap">Sumber & PDF</th>
                      <th className="py-3 px-4 font-semibold whitespace-nowrap">Status Link</th>
                      <th className="py-3 px-4 text-right font-semibold whitespace-nowrap">Aksi</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-stone-200">
                    {filteredDigitalBooks.length === 0 ? (
                      <tr>
                        <td colSpan={6} className="py-8 text-center text-stone-500">
                          Tidak ada buku digital yang sesuai dengan filter.
                        </td>
                      </tr>
                    ) : (
                      filteredDigitalBooks.map((book) => {
                        const safeSource = isSafeDisplayHref(book.sourceUrl);
                        const safePdf = isSafeDisplayHref(book.pdfUrl);
                        const lang = (book.language || 'id').toUpperCase();
                        return (
                          <tr key={book.id} className="hover:bg-stone-50/80 transition-colors">
                            <td className="py-3 px-4">
                              {book.coverUrl ? (
                                <img
                                  src={book.coverUrl}
                                  alt={book.title}
                                  referrerPolicy="no-referrer"
                                  className="w-10 h-14 object-cover rounded border border-stone-200"
                                />
                              ) : (
                                <div
                                  className="w-10 h-14 rounded flex items-center justify-center text-[9px] font-mono text-white font-bold"
                                  style={{ backgroundColor: book.accentColor || '#334155' }}
                                >
                                  {lang}
                                </div>
                              )}
                            </td>

                            <td className="py-3 px-4 max-w-[280px]">
                              <p className="font-bold text-stone-900 line-clamp-2">{book.title}</p>
                              <p className="text-[11px] text-stone-500 truncate mt-0.5">
                                {book.author} · {book.genre} · {book.publishedYear}
                              </p>
                            </td>

                            <td className="py-3 px-4 whitespace-nowrap">
                              <span className="font-mono text-[11px] font-semibold text-stone-700">
                                {lang === 'EN' ? 'EN · Inggris' : 'ID · Indonesia'}
                              </span>
                            </td>

                            <td className="py-3 px-4 max-w-[220px]">
                              <div className="space-y-0.5">
                                {safePdf ? (
                                  <a
                                    href={safePdf}
                                    target="_blank"
                                    rel="noreferrer"
                                    className="inline-flex items-center gap-1 font-mono text-[11px] text-amber-800 hover:underline truncate max-w-[200px]"
                                    title={safePdf}
                                  >
                                    <span className="truncate">{safePdf}</span>
                                    <ExternalLink className="w-3 h-3 shrink-0" />
                                  </a>
                                ) : (
                                  <span className="text-stone-400 text-[11px]">Teks Flipbook</span>
                                )}
                                {safeSource && safeSource !== safePdf && (
                                  <p className="text-[10px] text-stone-400 truncate max-w-[200px]">
                                    Src: {safeSource}
                                  </p>
                                )}
                              </div>
                            </td>

                            <td className="py-3 px-4 whitespace-nowrap">
                              {book.isLinkValid === true ? (
                                <span className="inline-flex items-center gap-1 px-2.5 py-0.5 rounded-full text-[11px] font-semibold bg-emerald-50 text-emerald-800 border border-emerald-200">
                                  <CheckCircle2 className="w-3 h-3" />
                                  <span>Link Aktif</span>
                                </span>
                              ) : book.isLinkValid === false ? (
                                <span className="inline-flex items-center gap-1 px-2.5 py-0.5 rounded-full text-[11px] font-bold bg-rose-600 text-white">
                                  <AlertOctagon className="w-3 h-3" />
                                  <span>Link Mati</span>
                                </span>
                              ) : (
                                <span className="inline-flex items-center gap-1 px-2.5 py-0.5 rounded-full text-[11px] font-medium bg-stone-100 text-stone-600">
                                  <HelpCircle className="w-3 h-3" />
                                  <span>Belum Dicek</span>
                                </span>
                              )}
                            </td>

                            <td className="py-3 px-4 text-right whitespace-nowrap">
                              <div className="inline-flex items-center gap-1">
                                <button
                                  type="button"
                                  onClick={() => onOpenBook(book)}
                                  title="Buka Flipbook Reader"
                                  className="p-1.5 text-stone-600 hover:text-stone-900 rounded border border-stone-200 cursor-pointer"
                                >
                                  <Eye className="w-3.5 h-3.5" />
                                </button>
                                <button
                                  type="button"
                                  onClick={() => handleOpenDigitalModal(book)}
                                  title="Edit Metadata E-Book"
                                  className="p-1.5 text-stone-600 hover:text-teal-800 rounded border border-stone-200 cursor-pointer"
                                >
                                  <Edit2 className="w-3.5 h-3.5" />
                                </button>
                                <button
                                  type="button"
                                  disabled={checkingSingleId === book.id || (!safePdf && !safeSource)}
                                  onClick={() => void handleRowHealthCheck(book.id)}
                                  title="Periksa Tautan PDF"
                                  className="px-2 py-1 text-[11px] font-semibold rounded bg-stone-900 text-white hover:bg-stone-800 disabled:opacity-40 cursor-pointer"
                                >
                                  {checkingSingleId === book.id ? 'Cek...' : 'Health'}
                                </button>
                                {staffUser.role === 'admin' && (
                                  <button
                                    type="button"
                                    onClick={() => void onDeleteDigitalBook(book.id)}
                                    title="Hapus E-Book"
                                    className="p-1.5 text-stone-500 hover:text-rose-600 rounded border border-stone-200 cursor-pointer"
                                  >
                                    <Trash2 className="w-3.5 h-3.5" />
                                  </button>
                                )}
                              </div>
                            </td>
                          </tr>
                        );
                      })
                    )}
                  </tbody>
                </table>
              </div>
            </div>
          </div>
        )}

        {/* ======================= TAB 3: SIRKULASI & PEMINJAMAN ======================= */}
        {activeTab === 'circulation' && (
          <div className="space-y-5">
            {/* Mode Switcher Banner: Table vs Kiosk Hologram Scene */}
            <div className="bg-white border border-stone-200 rounded-2xl p-4 shadow-xs flex flex-col sm:flex-row sm:items-center sm:justify-between gap-3">
              <div>
                <h2 className="text-sm font-bold text-stone-900">Meja Pustakawan & Sirkulasi Peminjaman</h2>
                <p className="text-xs text-stone-500 mt-0.5">
                  Pencatatan manual instan dengan auto-indexing buku fisik, tanpa barcode atau nomor eksemplar.
                </p>
              </div>

              <div className="flex items-center gap-1.5 p-1 rounded-xl bg-stone-100 border border-stone-200 shrink-0">
                <button
                  type="button"
                  onClick={() => setCirculationMode('table')}
                  className={`px-3 py-1.5 text-xs font-semibold rounded-lg transition-colors cursor-pointer ${
                    circulationMode === 'table'
                      ? 'bg-white text-stone-900 shadow-xs'
                      : 'text-stone-600 hover:text-stone-900'
                  }`}
                >
                  Mode Data Grid CMS
                </button>
                <button
                  type="button"
                  onClick={() => setCirculationMode('kiosk')}
                  className={`px-3 py-1.5 text-xs font-semibold rounded-lg transition-colors cursor-pointer ${
                    circulationMode === 'kiosk'
                      ? 'bg-teal-800 text-white shadow-xs'
                      : 'text-stone-600 hover:text-stone-900'
                  }`}
                >
                  Mode Kios Robot Hologram
                </button>
              </div>
            </div>

            {/* If Kiosk Mode: render the wide robot hologram scene requested by user */}
            {circulationMode === 'kiosk' && (
              <div className="relative w-full lg:aspect-[16/9] rounded-2xl overflow-hidden shadow-lg border border-stone-200 bg-[#F3EEE4]">
                <img
                  src={loansDeskWideScene}
                  alt="Asisten robot meja sirkulasi perpustakaan"
                  referrerPolicy="no-referrer"
                  className="w-full h-52 sm:h-72 lg:h-full object-cover object-left lg:object-center select-none"
                />
                <div
                  data-testid="kiosk-holo-box"
                  className="relative lg:absolute lg:left-[30.2%] lg:right-[7.4%] lg:top-[12.4%] lg:bottom-[17.6%] bg-white/95 lg:bg-white/80 backdrop-blur-md text-stone-900 border-t lg:border border-cyan-600/20 rounded-b-2xl lg:rounded-lg flex flex-col overflow-hidden shadow-sm p-4"
                >
                  <div className="flex items-center justify-between border-b border-stone-200 pb-2 mb-3">
                    <h3 className="text-xs font-bold text-stone-900">Kios Interaktif Peminjaman</h3>
                    <span className="text-[11px] text-teal-800 font-medium">Auto-Index Aktif</span>
                  </div>
                  <div className="flex-1 overflow-y-auto space-y-2 text-xs">
                    {loans.slice(0, 6).map((l) => (
                      <div key={l.id} className="p-2.5 bg-white/90 rounded border border-stone-200 flex items-center justify-between">
                        <div>
                          <p className="font-bold text-stone-900">{l.bookTitle}</p>
                          <p className="text-[11px] text-stone-500">
                            {l.userName} · Tempo {l.dueDate}
                          </p>
                        </div>
                        {!l.returnedAt && (
                          <button
                            type="button"
                            onClick={() => onReturnLoan(l.id)}
                            className="px-2.5 py-1 text-[11px] font-semibold bg-teal-800 text-white rounded cursor-pointer"
                          >
                            Kembalikan
                          </button>
                        )}
                      </div>
                    ))}
                  </div>
                </div>
              </div>
            )}

            {/* Quick Loan Creation Form */}
            <form
              onSubmit={handleCreateLoanSubmit}
              className="bg-white border border-stone-200 rounded-2xl p-5 shadow-xs space-y-4"
            >
              <div className="flex items-center justify-between border-b border-stone-100 pb-3">
                <div className="flex items-center gap-2 text-teal-800">
                  <ArrowRightLeft className="w-4 h-4" />
                  <h3 className="text-sm font-bold text-stone-900">Catat Peminjaman Buku Fisik</h3>
                </div>
                <span className="inline-flex items-center gap-1 text-[11px] font-medium text-teal-800 bg-teal-50 border border-teal-200 px-2 py-0.5 rounded">
                  <Sparkles className="w-3 h-3" />
                  <span>Auto-Index Master Otomatis</span>
                </span>
              </div>

              <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-3.5">
                <div>
                  <label htmlFor="cms-loan-user" className="block text-xs font-semibold text-stone-700 mb-1">
                    Anggota Peminjam
                  </label>
                  <select
                    id="cms-loan-user"
                    value={loanUserId || users[0]?.id || ''}
                    onChange={(e) => setLoanUserId(e.target.value)}
                    className="w-full px-3 py-2 text-xs bg-white text-stone-900 border border-stone-300 rounded-lg focus:outline-none focus-visible:ring-2 focus-visible:ring-teal-700"
                  >
                    {users.map((u) => (
                      <option key={u.id} value={u.id}>
                        {u.fullName} ({u.externalLmsId || u.role})
                      </option>
                    ))}
                  </select>
                </div>

                <div className="relative">
                  <label htmlFor="cms-loan-book" className="block text-xs font-semibold text-stone-700 mb-1">
                    Judul Buku Fisik (Ketik manual / cari)
                  </label>
                  <input
                    id="cms-loan-book"
                    type="text"
                    autoComplete="off"
                    value={loanBookTitle}
                    onFocus={() => setShowLoanSuggestions(true)}
                    onChange={(e) => handleLoanBookQueryChange(e.target.value)}
                    placeholder="Contoh: Buku Sejarah Kelas 10"
                    className="w-full px-3 py-2 text-xs bg-white text-stone-900 border border-stone-300 rounded-lg focus:outline-none focus-visible:ring-2 focus-visible:ring-teal-700"
                  />

                  {showLoanSuggestions && loanSuggestions.length > 0 && (
                    <div
                      role="listbox"
                      className="absolute left-0 right-0 top-full mt-1 z-30 max-h-44 overflow-y-auto bg-white border border-stone-300 rounded-lg shadow-lg divide-y divide-stone-100"
                    >
                      {loanSuggestions.map((item) => (
                        <button
                          key={item.id}
                          type="button"
                          role="option"
                          aria-selected={loanBookPhysicalId === item.id}
                          onClick={() => {
                            setLoanBookPhysicalId(item.id);
                            setLoanBookTitle(item.title);
                            setLoanBookIsbn(item.isbn !== '-' ? item.isbn : '');
                            setLoanBookAuthor(item.author);
                            setShowLoanSuggestions(false);
                          }}
                          className="w-full text-left px-3 py-2 hover:bg-teal-50 transition-colors cursor-pointer flex items-center justify-between gap-2"
                        >
                          <div className="min-w-0">
                            <p className="text-xs font-semibold text-stone-900 truncate">{item.title}</p>
                            <p className="text-[11px] text-stone-500 truncate">
                              {item.author} · Rak {item.shelfCode}
                            </p>
                          </div>
                          <span className="text-[11px] font-mono text-teal-800 shrink-0">
                            Stok {item.availableCopies}/{item.totalCopies}
                          </span>
                        </button>
                      ))}
                    </div>
                  )}
                </div>

                <div>
                  <label htmlFor="cms-loan-duration" className="block text-xs font-semibold text-stone-700 mb-1">
                    Durasi Peminjaman (Hari)
                  </label>
                  <input
                    id="cms-loan-duration"
                    type="number"
                    min={1}
                    max={30}
                    value={loanDurationDays}
                    onChange={(e) => setLoanDurationDays(Number(e.target.value) || 7)}
                    className="w-full px-3 py-2 text-xs font-mono tabular-nums bg-white text-stone-900 border border-stone-300 rounded-lg"
                  />
                </div>
              </div>

              <div className="grid grid-cols-1 sm:grid-cols-2 gap-3.5">
                <div>
                  <label htmlFor="cms-loan-isbn" className="block text-[11px] font-semibold text-stone-600 mb-1">
                    ISBN (Opsional)
                  </label>
                  <input
                    id="cms-loan-isbn"
                    type="text"
                    value={loanBookIsbn}
                    onChange={(e) => {
                      setLoanBookIsbn(e.target.value);
                      setLoanBookPhysicalId('');
                    }}
                    placeholder="978-602-..."
                    className="w-full px-3 py-1.5 text-xs font-mono bg-white text-stone-900 border border-stone-300 rounded-lg"
                  />
                </div>
                <div>
                  <label htmlFor="cms-loan-author" className="block text-[11px] font-semibold text-stone-600 mb-1">
                    Penulis / Penerbit (Opsional)
                  </label>
                  <input
                    id="cms-loan-author"
                    type="text"
                    value={loanBookAuthor}
                    onChange={(e) => setLoanBookAuthor(e.target.value)}
                    placeholder="Penulis buku baru"
                    className="w-full px-3 py-1.5 text-xs bg-white text-stone-900 border border-stone-300 rounded-lg"
                  />
                </div>
              </div>

              {!loanBookPhysicalId && loanBookTitle.trim() && (
                <p className="text-[11px] text-teal-800 bg-teal-50 border border-teal-200 rounded-lg px-3 py-2">
                  Buku &ldquo;{loanBookTitle.trim()}&rdquo; akan otomatis diindeks ke master data buku fisik.
                </p>
              )}

              {loanError && (
                <p className="text-xs font-medium text-rose-700 bg-rose-50 border border-rose-200 rounded-lg px-3 py-2">
                  {loanError}
                </p>
              )}

              <div className="flex justify-end">
                <button
                  type="submit"
                  disabled={loanSubmitting}
                  className="px-5 py-2 text-xs font-bold rounded-lg bg-teal-800 hover:bg-teal-900 text-white transition-colors disabled:opacity-50 cursor-pointer"
                >
                  {loanSubmitting ? 'Menyimpan...' : 'Simpan Peminjaman'}
                </button>
              </div>
            </form>

            {/* Circulation Data Table */}
            <div className="bg-white border border-stone-200 rounded-2xl p-4 shadow-xs space-y-3">
              <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-3">
                <div className="flex items-center gap-2 flex-1 max-w-md">
                  <div className="relative flex-1">
                    <Search className="w-4 h-4 text-stone-400 absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none" />
                    <input
                      type="search"
                      placeholder="Cari nama peminjam atau judul buku..."
                      value={loanSearch}
                      onChange={(e) => setLoanSearch(e.target.value)}
                      className="w-full pl-9 pr-3 py-1.5 text-xs bg-stone-50 border border-stone-300 rounded-lg"
                    />
                  </div>
                </div>

                <div className="flex items-center gap-1.5 p-1 rounded-lg bg-stone-100 border border-stone-200">
                  <button
                    type="button"
                    onClick={() => setLoanStatusFilter('all')}
                    className={`px-2.5 py-1 text-[11px] font-semibold rounded-md transition-colors cursor-pointer ${
                      loanStatusFilter === 'all' ? 'bg-white text-stone-900 shadow-2xs' : 'text-stone-600'
                    }`}
                  >
                    Semua
                  </button>
                  <button
                    type="button"
                    onClick={() => setLoanStatusFilter('active')}
                    className={`px-2.5 py-1 text-[11px] font-semibold rounded-md transition-colors cursor-pointer ${
                      loanStatusFilter === 'active' ? 'bg-white text-teal-800 shadow-2xs' : 'text-stone-600'
                    }`}
                  >
                    Aktif
                  </button>
                  <button
                    type="button"
                    onClick={() => setLoanStatusFilter('overdue')}
                    className={`px-2.5 py-1 text-[11px] font-semibold rounded-md transition-colors cursor-pointer ${
                      loanStatusFilter === 'overdue' ? 'bg-white text-rose-800 shadow-2xs' : 'text-stone-600'
                    }`}
                  >
                    Terlambat
                  </button>
                  <button
                    type="button"
                    onClick={() => setLoanStatusFilter('returned')}
                    className={`px-2.5 py-1 text-[11px] font-semibold rounded-md transition-colors cursor-pointer ${
                      loanStatusFilter === 'returned' ? 'bg-white text-stone-900 shadow-2xs' : 'text-stone-600'
                    }`}
                  >
                    Selesai
                  </button>
                </div>
              </div>

              <div className="overflow-x-auto rounded-xl border border-stone-200">
                <table className="w-full text-left text-xs">
                  <thead className="bg-stone-50 border-b border-stone-200 text-stone-600">
                    <tr>
                      <th className="py-2.5 px-3 font-semibold whitespace-nowrap">Peminjam</th>
                      <th className="py-2.5 px-3 font-semibold whitespace-nowrap">Judul Buku</th>
                      <th className="py-2.5 px-3 font-semibold whitespace-nowrap">Tgl Pinjam</th>
                      <th className="py-2.5 px-3 font-semibold whitespace-nowrap">Jatuh Tempo</th>
                      <th className="py-2.5 px-3 font-semibold whitespace-nowrap">Status</th>
                      <th className="py-2.5 px-3 text-right font-semibold whitespace-nowrap">Aksi</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-stone-200">
                    {filteredLoans.length === 0 ? (
                      <tr>
                        <td colSpan={6} className="py-8 text-center text-stone-500">
                          Tidak ada data sirkulasi yang sesuai filter.
                        </td>
                      </tr>
                    ) : (
                      filteredLoans.map((loan) => (
                        <tr key={loan.id} className="hover:bg-stone-50/80 transition-colors">
                          <td className="py-2.5 px-3 font-semibold text-stone-900 whitespace-nowrap">
                            {loan.userName}
                          </td>
                          <td className="py-2.5 px-3 text-stone-800 max-w-[260px] truncate" title={loan.bookTitle}>
                            {loan.bookTitle}
                          </td>
                          <td className="py-2.5 px-3 font-mono tabular-nums text-stone-500 whitespace-nowrap">
                            {loan.borrowedAt}
                          </td>
                          <td className="py-2.5 px-3 font-mono tabular-nums whitespace-nowrap">
                            <span className={loan.status === 'overdue' ? 'text-rose-700 font-bold' : 'text-stone-700'}>
                              {loan.dueDate}
                            </span>
                          </td>
                          <td className="py-2.5 px-3 whitespace-nowrap">
                            {loan.status === 'returned' ? (
                              <span className="inline-flex items-center gap-1 text-emerald-700 font-semibold">
                                <CheckCircle2 className="w-3.5 h-3.5" />
                                <span>Dikembalikan</span>
                              </span>
                            ) : loan.status === 'overdue' ? (
                              <span className="inline-flex items-center gap-1 text-rose-700 font-semibold">
                                <AlertTriangle className="w-3.5 h-3.5" />
                                <span>Melewati Tempo</span>
                              </span>
                            ) : (
                              <span className="inline-flex items-center gap-1 text-teal-700 font-semibold">
                                <Clock className="w-3.5 h-3.5" />
                                <span>Aktif</span>
                              </span>
                            )}
                          </td>
                          <td className="py-2.5 px-3 text-right whitespace-nowrap">
                            <div className="inline-flex items-center gap-1.5">
                              {!loan.returnedAt && (
                                <button
                                  type="button"
                                  onClick={() => onReturnLoan(loan.id)}
                                  className="px-2.5 py-1 text-[11px] font-semibold bg-teal-800 text-white rounded hover:bg-teal-900 cursor-pointer"
                                >
                                  Kembalikan
                                </button>
                              )}
                              <button
                                type="button"
                                onClick={() => onDeleteLoan(loan.id)}
                                aria-label={`Hapus peminjaman ${loan.bookTitle}`}
                                className="p-1 text-stone-400 hover:text-rose-600 rounded cursor-pointer"
                              >
                                <Trash2 className="w-3.5 h-3.5" />
                              </button>
                            </div>
                          </td>
                        </tr>
                      ))
                    )}
                  </tbody>
                </table>
              </div>
            </div>

            {/* Merged Reservasi Section inside Sirkulasi & Reservasi */}
            <div className="grid grid-cols-1 md:grid-cols-12 gap-5 pt-2">
              {/* Form Tambah Reservasi */}
              <form
                onSubmit={handleReservationSubmit}
                className="md:col-span-5 bg-white border border-stone-200 rounded-2xl p-5 shadow-xs space-y-3.5"
              >
                <div className="flex items-center gap-2 text-teal-800 border-b border-stone-100 pb-2.5">
                  <CalendarCheck2 className="w-4 h-4" />
                  <h3 className="text-sm font-bold text-stone-900">Buat Reservasi Baru</h3>
                </div>

                <div>
                  <label htmlFor="cms-res-user" className="block text-xs font-semibold text-stone-700 mb-1">
                    Anggota
                  </label>
                  <select
                    id="cms-res-user"
                    value={resUserId || users[0]?.id || ''}
                    onChange={(e) => setResUserId(e.target.value)}
                    className="w-full px-3 py-2 text-xs bg-white text-stone-900 border border-stone-300 rounded-lg"
                  >
                    {users.map((u) => (
                      <option key={u.id} value={u.id}>
                        {u.fullName} ({u.externalLmsId || u.role})
                      </option>
                    ))}
                  </select>
                </div>

                <div>
                  <label htmlFor="cms-res-book" className="block text-xs font-semibold text-stone-700 mb-1">
                    Buku Fisik
                  </label>
                  <select
                    id="cms-res-book"
                    value={resBookId || physicalBooks[0]?.id || ''}
                    onChange={(e) => setResBookId(e.target.value)}
                    className="w-full px-3 py-2 text-xs bg-white text-stone-900 border border-stone-300 rounded-lg"
                  >
                    {physicalBooks.map((b) => (
                      <option key={b.id} value={b.id}>
                        {b.title} (Sisa {b.availableCopies}/{b.totalCopies} di {b.shelfCode})
                      </option>
                    ))}
                  </select>
                </div>

                {resError && (
                  <p className="text-xs text-rose-700 bg-rose-50 border border-rose-200 rounded-lg p-2.5">
                    {resError}
                  </p>
                )}

                <button
                  type="submit"
                  disabled={resSubmitting}
                  className="w-full py-2.5 text-xs font-bold rounded-lg bg-teal-800 text-white hover:bg-teal-900 transition-colors disabled:opacity-50 cursor-pointer"
                >
                  {resSubmitting ? 'Memproses...' : 'Simpan Antrean Reservasi'}
                </button>
              </form>

              {/* Antrean Reservasi Table */}
              <div className="md:col-span-7 bg-white border border-stone-200 rounded-2xl p-5 shadow-xs">
                <h3 className="text-sm font-bold text-stone-900 mb-3">Daftar Antrean Reservasi</h3>
                {reservations.length === 0 ? (
                  <p className="py-12 text-center text-xs text-stone-500">
                    Belum ada antrean reservasi buku fisik.
                  </p>
                ) : (
                  <div className="divide-y divide-stone-100">
                    {reservations.map((res) => (
                      <div
                        key={res.id}
                        className="py-3 flex flex-wrap items-center justify-between gap-3 text-xs"
                      >
                        <div className="min-w-0">
                          <p className="font-bold text-stone-900 truncate">{res.bookTitle}</p>
                          <p className="text-[11px] text-stone-500">
                            {res.userName} · Berlaku s.d.{' '}
                            <span className="font-mono tabular-nums">{res.expiresAt.slice(0, 10)}</span>
                          </p>
                        </div>
                        <div className="flex items-center gap-1.5 shrink-0">
                          <span className="text-[11px] font-mono text-stone-600 capitalize px-2 py-0.5 rounded bg-stone-100">
                            {res.status}
                          </span>
                          {res.status === 'pending' && (
                            <>
                              <button
                                type="button"
                                onClick={() => onUpdateReservation(res.id, 'fulfilled')}
                                className="px-2.5 py-1 text-[11px] font-semibold bg-emerald-700 text-white rounded hover:bg-emerald-800 cursor-pointer"
                              >
                                Penuhi
                              </button>
                              <button
                                type="button"
                                onClick={() => onUpdateReservation(res.id, 'cancelled')}
                                className="px-2.5 py-1 text-[11px] font-medium border border-stone-300 text-stone-700 rounded hover:bg-stone-50 cursor-pointer"
                              >
                                Batalkan
                              </button>
                            </>
                          )}
                        </div>
                      </div>
                    ))}
                  </div>
                )}
              </div>
            </div>
          </div>
        )}

        {/* ======================= TAB 5: INVENTARIS BUKU FISIK ======================= */}
        {activeTab === 'inventory' && (
          <div className="space-y-5">
            <div className="bg-white border border-stone-200 rounded-2xl p-4 shadow-xs flex flex-col sm:flex-row sm:items-center justify-between gap-3">
              <div className="relative flex-1 max-w-md">
                <Search className="w-4 h-4 text-stone-400 absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none" />
                <input
                  type="search"
                  placeholder="Cari buku fisik, penulis, ISBN, atau kode rak..."
                  value={inventorySearch}
                  onChange={(e) => setInventorySearch(e.target.value)}
                  className="w-full pl-9 pr-3 py-1.5 text-xs bg-stone-50 border border-stone-300 rounded-lg"
                />
              </div>

              <button
                type="button"
                onClick={() => handleOpenPhysicalModal()}
                className="inline-flex items-center gap-1.5 px-3.5 py-2 text-xs font-bold rounded-lg bg-teal-800 hover:bg-teal-900 text-white shadow-xs cursor-pointer"
              >
                <Plus className="w-3.5 h-3.5" />
                <span>Tambah Buku Fisik Baru</span>
              </button>
            </div>

            {inventoryActionError && (
              <div
                role="alert"
                className="flex items-center justify-between gap-3 rounded-xl border border-rose-200 bg-rose-50 px-4 py-2.5 text-xs font-medium text-rose-800"
              >
                <span>{inventoryActionError}</span>
                <button
                  type="button"
                  onClick={() => setInventoryActionError(null)}
                  className="text-rose-600 hover:text-rose-900 cursor-pointer"
                  aria-label="Tutup pesan error"
                >
                  <X className="w-3.5 h-3.5" />
                </button>
              </div>
            )}

            <div className="bg-white border border-stone-200 rounded-2xl shadow-xs overflow-hidden">
              <div className="overflow-x-auto">
                <table className="w-full text-left text-xs">
                  <thead className="bg-stone-50 border-b border-stone-200 text-stone-600">
                    <tr>
                      <th className="py-3 px-4 font-semibold whitespace-nowrap">Judul Buku Fisik</th>
                      <th className="py-3 px-4 font-semibold whitespace-nowrap">Penulis & Genre</th>
                      <th className="py-3 px-4 font-semibold whitespace-nowrap">ISBN</th>
                      <th className="py-3 px-4 font-semibold whitespace-nowrap">Kode Rak</th>
                      <th className="py-3 px-4 font-semibold whitespace-nowrap">Stok Eksemplar</th>
                      <th className="py-3 px-4 text-right font-semibold whitespace-nowrap">Aksi</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-stone-200">
                    {filteredPhysicalBooks.length === 0 ? (
                      <tr>
                        <td colSpan={6} className="py-8 text-center text-stone-500">
                          Tidak ada buku fisik yang ditemukan.
                        </td>
                      </tr>
                    ) : (
                      filteredPhysicalBooks.map((book) => (
                        <tr key={book.id} className="hover:bg-stone-50/80 transition-colors">
                          <td className="py-3 px-4 font-bold text-stone-900 max-w-[280px]">
                            {book.title}
                          </td>
                          <td className="py-3 px-4 text-stone-600">
                            {book.author} · {book.genre}
                          </td>
                          <td className="py-3 px-4 font-mono text-[11px] text-stone-500">
                            {book.isbn}
                          </td>
                          <td className="py-3 px-4 font-mono text-xs font-semibold text-teal-800">
                            {book.shelfCode}
                          </td>
                          <td className="py-3 px-4 font-mono tabular-nums whitespace-nowrap">
                            <span className="font-bold text-stone-900">{book.availableCopies}</span>
                            <span className="text-stone-400"> / {book.totalCopies} tersedia</span>
                          </td>
                          <td className="py-3 px-4 text-right whitespace-nowrap">
                            <div className="inline-flex items-center gap-1.5">
                              <button
                                type="button"
                                onClick={() => handleOpenPhysicalModal(book)}
                                className="px-2.5 py-1 text-[11px] font-semibold rounded bg-stone-100 hover:bg-stone-200 text-stone-800 cursor-pointer"
                              >
                                Edit Stok/Rak
                              </button>
                              {staffUser.role === 'admin' && (
                                <button
                                  type="button"
                                  onClick={async () => {
                                    setInventoryActionError(null);
                                    const err = await onDeletePhysicalBook(book.id);
                                    if (err) setInventoryActionError(err);
                                    else await onRefreshAll();
                                  }}
                                  className="p-1 text-stone-400 hover:text-rose-600 rounded cursor-pointer"
                                  title="Hapus buku fisik"
                                >
                                  <Trash2 className="w-3.5 h-3.5" />
                                </button>
                              )}
                            </div>
                          </td>
                        </tr>
                      ))
                    )}
                  </tbody>
                </table>
              </div>
            </div>
          </div>
        )}

        {/* ======================= TAB 6: DATA ANGGOTA ======================= */}
        {activeTab === 'members' && (
          <div className="space-y-5">
            <div className="bg-white border border-stone-200 rounded-2xl p-4 shadow-xs flex flex-col sm:flex-row sm:items-center justify-between gap-3">
              <div className="relative flex-1 max-w-md">
                <Search className="w-4 h-4 text-stone-400 absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none" />
                <input
                  type="search"
                  placeholder="Cari nama anggota, email, atau nomor identitas..."
                  value={memberSearch}
                  onChange={(e) => setMemberSearch(e.target.value)}
                  className="w-full pl-9 pr-3 py-1.5 text-xs bg-stone-50 border border-stone-300 rounded-lg"
                />
              </div>

              <button
                type="button"
                onClick={() => {
                  setUserFormName('');
                  setUserFormEmail('');
                  setUserFormLmsId('');
                  setUserFormRole('member');
                  setUserFormError(null);
                  setUserModalOpen(true);
                }}
                className="inline-flex items-center gap-1.5 px-3.5 py-2 text-xs font-bold rounded-lg bg-teal-800 hover:bg-teal-900 text-white shadow-xs cursor-pointer"
              >
                <UserPlus className="w-3.5 h-3.5" />
                <span>Daftarkan Anggota Baru</span>
              </button>
            </div>

            {memberActionError && (
              <div
                role="alert"
                className="flex items-center justify-between gap-3 rounded-xl border border-rose-200 bg-rose-50 px-4 py-2.5 text-xs font-medium text-rose-800"
              >
                <span>{memberActionError}</span>
                <button
                  type="button"
                  onClick={() => setMemberActionError(null)}
                  className="text-rose-600 hover:text-rose-900 cursor-pointer"
                  aria-label="Tutup pesan error"
                >
                  <X className="w-3.5 h-3.5" />
                </button>
              </div>
            )}

            <div className="bg-white border border-stone-200 rounded-2xl shadow-xs overflow-hidden">
              <div className="overflow-x-auto">
                <table className="w-full text-left text-xs">
                  <thead className="bg-stone-50 border-b border-stone-200 text-stone-600">
                    <tr>
                      <th className="py-3 px-4 font-semibold whitespace-nowrap">Nama Anggota</th>
                      <th className="py-3 px-4 font-semibold whitespace-nowrap">Email</th>
                      <th className="py-3 px-4 font-semibold whitespace-nowrap">ID Identitas / NIS</th>
                      <th className="py-3 px-4 font-semibold whitespace-nowrap">Peran</th>
                      <th className="py-3 px-4 font-semibold whitespace-nowrap">Pinjaman Aktif</th>
                      <th className="py-3 px-4 text-right font-semibold whitespace-nowrap">Aksi</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-stone-200">
                    {filteredUsers.length === 0 ? (
                      <tr>
                        <td colSpan={6} className="py-8 text-center text-stone-500">
                          Tidak ada anggota yang cocok dengan pencarian.
                        </td>
                      </tr>
                    ) : (
                      filteredUsers.map((u) => {
                        const activeCount = loans.filter((l) => l.userId === u.id && !l.returnedAt).length;
                        return (
                          <tr key={u.id} className="hover:bg-stone-50/80 transition-colors">
                            <td className="py-3 px-4 font-bold text-stone-900">{u.fullName}</td>
                            <td className="py-3 px-4 text-stone-600">{u.email}</td>
                            <td className="py-3 px-4 font-mono text-[11px] text-teal-800">
                              {u.externalLmsId || '-'}
                            </td>
                            <td className="py-3 px-4 uppercase font-mono text-[11px]">
                              <span className="px-2 py-0.5 rounded bg-stone-100 border border-stone-200">
                                {u.role}
                              </span>
                            </td>
                            <td className="py-3 px-4 font-mono tabular-nums">
                              {activeCount > 0 ? (
                                <span className="text-teal-800 font-bold">{activeCount} buku</span>
                              ) : (
                                <span className="text-stone-400">0</span>
                              )}
                            </td>
                            <td className="py-3 px-4 text-right whitespace-nowrap">
                              {staffUser.role === 'admin' && (
                                <button
                                  type="button"
                                  onClick={async () => {
                                    setMemberActionError(null);
                                    const err = await onDeleteUser(u.id);
                                    if (err) setMemberActionError(err);
                                    else await onRefreshAll();
                                  }}
                                  className="p-1 text-stone-400 hover:text-rose-600 rounded cursor-pointer"
                                  title="Hapus Anggota"
                                >
                                  <Trash2 className="w-3.5 h-3.5" />
                                </button>
                              )}
                            </td>
                          </tr>
                        );
                      })
                    )}
                  </tbody>
                </table>
              </div>
            </div>
          </div>
        )}

        {/* ======================= TAB 7: INTEGRASI LMS & API ======================= */}
        {activeTab === 'lms' && (
          <div className="space-y-6">
            <div className="grid grid-cols-1 md:grid-cols-2 gap-6">
              {/* API Key & Live Pull Tester */}
              <div className="bg-white border border-stone-200 rounded-2xl p-5 shadow-xs space-y-4">
                <div className="flex items-center gap-2 text-teal-800 border-b border-stone-100 pb-3">
                  <KeyRound className="w-4 h-4" />
                  <h3 className="text-sm font-bold text-stone-900">Kunci API & Uji Endpoint LMS</h3>
                </div>

                <div className="space-y-3">
                  <div>
                    <div className="flex items-center justify-between mb-1">
                      <label htmlFor="lms-test-key" className="block text-xs font-semibold text-stone-700">
                        Header X-API-Key Aktif
                      </label>
                      {onGenerateLmsKey && staffUser.role === 'admin' && (
                        <button
                          type="button"
                          onClick={async () => {
                            const createdKey = await onGenerateLmsKey();
                            if (createdKey) {
                              setLmsApiKey(createdKey);
                              setLmsTestResult('API Key baru berhasil dibuat untuk institusi.');
                            }
                          }}
                          className="text-[11px] font-semibold text-teal-800 hover:underline cursor-pointer"
                        >
                          + Buat API Key Baru
                        </button>
                      )}
                    </div>
                    <input
                      id="lms-test-key"
                      type="text"
                      placeholder="Tempel X-API-Key atau buat kunci baru"
                      value={lmsApiKey}
                      onChange={(e) => setLmsApiKey(e.target.value)}
                      className="w-full px-3 py-2 text-xs font-mono bg-stone-50 border border-stone-300 rounded-lg"
                    />
                  </div>

                  <div className="grid grid-cols-2 gap-2.5 pt-1">
                    <button
                      type="button"
                      disabled={lmsSyncing}
                      onClick={async () => {
                        setLmsSyncing(true);
                        const msg = await onFetchLmsEndpoint(lmsApiKey.trim(), 'books');
                        setLmsSyncing(false);
                        setLmsTestResult(msg);
                      }}
                      className="py-2 px-3 text-xs font-semibold rounded-lg bg-stone-900 text-white hover:bg-stone-800 disabled:opacity-50 cursor-pointer"
                    >
                      GET /api/v1/lms/books
                    </button>

                    <button
                      type="button"
                      disabled={lmsSyncing}
                      onClick={async () => {
                        setLmsSyncing(true);
                        const msg = await onFetchLmsEndpoint(lmsApiKey.trim(), 'loans');
                        setLmsSyncing(false);
                        setLmsTestResult(msg);
                      }}
                      className="py-2 px-3 text-xs font-semibold rounded-lg bg-stone-900 text-white hover:bg-stone-800 disabled:opacity-50 cursor-pointer"
                    >
                      GET /api/v1/lms/loans
                    </button>
                  </div>

                  {lmsTestResult && (
                    <p className="text-xs p-3 rounded-lg bg-teal-50 border border-teal-200 text-teal-900 font-mono">
                      {lmsTestResult}
                    </p>
                  )}
                </div>
              </div>

              {/* LMS Users Bulk Sync Form */}
              <div className="bg-white border border-stone-200 rounded-2xl p-5 shadow-xs space-y-4">
                <div className="flex items-center gap-2 text-teal-800 border-b border-stone-100 pb-3">
                  <Users className="w-4 h-4" />
                  <h3 className="text-sm font-bold text-stone-900">Sinkronisasi Massal Siswa/Pengguna LMS</h3>
                </div>

                <div className="space-y-3">
                  <div>
                    <label htmlFor="lms-inst-code" className="block text-xs font-semibold text-stone-700 mb-1">
                      Kode Institusi Kampus / Sekolah
                    </label>
                    <input
                      id="lms-inst-code"
                      type="text"
                      value={lmsInstCode}
                      onChange={(e) => setLmsInstCode(e.target.value)}
                      className="w-full px-3 py-2 text-xs font-mono bg-stone-50 border border-stone-300 rounded-lg"
                    />
                  </div>

                  <button
                    type="button"
                    disabled={lmsSyncing}
                    onClick={async () => {
                      setLmsSyncing(true);
                      const msg = await onSyncLmsUsers(lmsApiKey.trim(), lmsInstCode.trim());
                      setLmsSyncing(false);
                      setLmsTestResult(msg);
                      await onRefreshAll();
                    }}
                    className="w-full py-2.5 text-xs font-bold rounded-lg bg-teal-800 hover:bg-teal-900 text-white transition-colors disabled:opacity-50 cursor-pointer"
                  >
                    {lmsSyncing ? 'Menyinkronkan...' : 'Sinkronkan Siswa dari LMS (POST)'}
                  </button>
                </div>
              </div>
            </div>

            {/* Flipbook Iframe Embed Generator for Moodle / Google Classroom */}
            <div className="bg-white border border-stone-200 rounded-2xl p-5 shadow-xs space-y-3">
              <h3 className="text-sm font-bold text-stone-900">Generator Iframe Embed Flipbook LMS</h3>
              <p className="text-xs text-stone-500">
                Semprotkan buku digital ke LMS institusi (Moodle, Canvas, atau Google Classroom) dalam format kanvas 2D flipbook:
              </p>
              <div className="grid grid-cols-1 sm:grid-cols-2 gap-3 pt-1">
                <div>
                  <label htmlFor="embed-book-select" className="block text-xs font-semibold text-stone-700 mb-1">
                    Pilih Buku Digital
                  </label>
                  <select
                    id="embed-book-select"
                    value={selectedEmbedBookId || digitalBooks[0]?.id || ''}
                    onChange={(e) => setSelectedEmbedBookId(e.target.value)}
                    className="w-full px-3 py-2 text-xs bg-white text-stone-900 border border-stone-300 rounded-lg"
                  >
                    {digitalBooks.map((b) => (
                      <option key={b.id} value={b.id}>
                        {b.title} ({b.author})
                      </option>
                    ))}
                  </select>
                </div>
                <div>
                  <label htmlFor="embed-code-preview" className="block text-xs font-semibold text-stone-700 mb-1">
                    Kode HTML Iframe Siap Pakai
                  </label>
                  <input
                    id="embed-code-preview"
                    readOnly
                    value={`<iframe src="${window.location.origin}/embed/book/${selectedEmbedBookId || 'bk-001'}?token=demo-token" width="100%" height="600" frameborder="0"></iframe>`}
                    className="w-full px-3 py-2 text-xs font-mono bg-stone-100 text-stone-700 border border-stone-300 rounded-lg select-all"
                  />
                </div>
              </div>
            </div>
          </div>
        )}
      </main>

      {/* ======================= MODAL: DIGITAL BOOK CREATE / EDIT ======================= */}
      {digitalModalOpen && (
        <div className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-slate-950/40 backdrop-blur-xs">
          <div className="bg-white border border-stone-200 rounded-2xl shadow-xl w-full max-w-xl max-h-[90vh] overflow-y-auto p-6 space-y-4">
            <div className="flex items-center justify-between border-b border-stone-200 pb-3">
              <h3 className="text-sm font-bold text-stone-900">
                {editingDigitalBook ? 'Edit Metadata E-Book' : 'Tambah E-Book Digital Manual'}
              </h3>
              <button
                type="button"
                onClick={() => setDigitalModalOpen(false)}
                className="p-1 text-stone-400 hover:text-stone-900 rounded cursor-pointer"
              >
                <X className="w-4 h-4" />
              </button>
            </div>

            <form onSubmit={handleDigitalFormSubmit} className="space-y-3.5">
              <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
                <div>
                  <label className="block text-xs font-semibold text-stone-700 mb-1">Judul Buku *</label>
                  <input
                    type="text"
                    required
                    value={digitalFormTitle}
                    onChange={(e) => setDigitalFormTitle(e.target.value)}
                    placeholder="Contoh: Dasar-Dasar Logika Pemrograman"
                    className="w-full px-3 py-2 text-xs border border-stone-300 rounded-lg"
                  />
                </div>
                <div>
                  <label className="block text-xs font-semibold text-stone-700 mb-1">Penulis *</label>
                  <input
                    type="text"
                    required
                    value={digitalFormAuthor}
                    onChange={(e) => setDigitalFormAuthor(e.target.value)}
                    placeholder="Nama penulis atau penyusun"
                    className="w-full px-3 py-2 text-xs border border-stone-300 rounded-lg"
                  />
                </div>
              </div>

              <div className="grid grid-cols-1 sm:grid-cols-3 gap-3">
                <div>
                  <label className="block text-xs font-semibold text-stone-700 mb-1">Kategori / Genre</label>
                  <select
                    value={digitalFormGenre}
                    onChange={(e) => setDigitalFormGenre(e.target.value)}
                    className="w-full px-2.5 py-2 text-xs border border-stone-300 rounded-lg bg-white"
                  >
                    <option value="Teknologi">Teknologi</option>
                    <option value="Sains">Sains</option>
                    <option value="Sejarah">Sejarah</option>
                    <option value="Fiksi">Fiksi</option>
                    <option value="Sastra">Sastra</option>
                  </select>
                </div>
                <div>
                  <label className="block text-xs font-semibold text-stone-700 mb-1">Bahasa</label>
                  <select
                    value={digitalFormLanguage}
                    onChange={(e) => setDigitalFormLanguage(e.target.value)}
                    className="w-full px-2.5 py-2 text-xs border border-stone-300 rounded-lg bg-white"
                  >
                    <option value="id">Indonesia (ID)</option>
                    <option value="en">Inggris (EN)</option>
                  </select>
                </div>
                <div>
                  <label className="block text-xs font-semibold text-stone-700 mb-1">Tahun Terbit</label>
                  <input
                    type="number"
                    value={digitalFormYear}
                    onChange={(e) => setDigitalFormYear(Number(e.target.value) || 2026)}
                    className="w-full px-3 py-2 text-xs font-mono border border-stone-300 rounded-lg"
                  />
                </div>
              </div>

              <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
                <div>
                  <label className="block text-xs font-semibold text-stone-700 mb-1">ISBN</label>
                  <input
                    type="text"
                    value={digitalFormIsbn}
                    onChange={(e) => setDigitalFormIsbn(e.target.value)}
                    placeholder="978-602-..."
                    className="w-full px-3 py-2 text-xs font-mono border border-stone-300 rounded-lg"
                  />
                </div>
                <div>
                  <label className="block text-xs font-semibold text-stone-700 mb-1">Penerbit</label>
                  <input
                    type="text"
                    value={digitalFormPublisher}
                    onChange={(e) => setDigitalFormPublisher(e.target.value)}
                    placeholder="Nama institusi / penerbit"
                    className="w-full px-3 py-2 text-xs border border-stone-300 rounded-lg"
                  />
                </div>
              </div>

              <div>
                <label className="block text-xs font-semibold text-stone-700 mb-1">Tautan Dokumen PDF</label>
                <input
                  type="url"
                  value={digitalFormPdfUrl}
                  onChange={(e) => setDigitalFormPdfUrl(e.target.value)}
                  placeholder="https://domain.com/buku.pdf"
                  className="w-full px-3 py-2 text-xs font-mono border border-stone-300 rounded-lg"
                />
              </div>

              <div>
                <label className="block text-xs font-semibold text-stone-700 mb-1">Tautan Gambar Sampul (Cover URL)</label>
                <input
                  type="url"
                  value={digitalFormCoverUrl}
                  onChange={(e) => setDigitalFormCoverUrl(e.target.value)}
                  placeholder="https://domain.com/cover.png"
                  className="w-full px-3 py-2 text-xs font-mono border border-stone-300 rounded-lg"
                />
              </div>

              <div>
                <label className="block text-xs font-semibold text-stone-700 mb-1">Sinopsis Ringkas</label>
                <textarea
                  rows={3}
                  value={digitalFormSynopsis}
                  onChange={(e) => setDigitalFormSynopsis(e.target.value)}
                  placeholder="Ringkasan isi e-book untuk pembaca..."
                  className="w-full px-3 py-2 text-xs border border-stone-300 rounded-lg"
                />
              </div>

              {digitalFormError && (
                <p className="text-xs text-rose-700 bg-rose-50 border border-rose-200 rounded-lg p-2.5">
                  {digitalFormError}
                </p>
              )}

              <div className="flex items-center justify-end gap-2.5 pt-2">
                <button
                  type="button"
                  onClick={() => setDigitalModalOpen(false)}
                  className="px-4 py-2 text-xs font-semibold text-stone-700 hover:bg-stone-100 rounded-lg cursor-pointer"
                >
                  Batal
                </button>
                <button
                  type="submit"
                  disabled={digitalFormSubmitting}
                  className="px-5 py-2 text-xs font-bold rounded-lg bg-teal-800 hover:bg-teal-900 text-white disabled:opacity-50 cursor-pointer"
                >
                  {digitalFormSubmitting ? 'Menyimpan...' : 'Simpan E-Book'}
                </button>
              </div>
            </form>
          </div>
        </div>
      )}

      {/* ======================= MODAL: PHYSICAL BOOK CREATE / EDIT ======================= */}
      {physicalModalOpen && (
        <div className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-slate-950/40 backdrop-blur-xs">
          <div className="bg-white border border-stone-200 rounded-2xl shadow-xl w-full max-w-md p-6 space-y-4">
            <div className="flex items-center justify-between border-b border-stone-200 pb-3">
              <h3 className="text-sm font-bold text-stone-900">
                {editingPhysicalBook ? 'Edit Stok & Lokasi Rak Buku Fisik' : 'Tambah Buku Fisik Baru'}
              </h3>
              <button
                type="button"
                onClick={() => setPhysicalModalOpen(false)}
                className="p-1 text-stone-400 hover:text-stone-900 rounded cursor-pointer"
              >
                <X className="w-4 h-4" />
              </button>
            </div>

            <form onSubmit={handlePhysicalFormSubmit} className="space-y-3.5">
              <div>
                <label className="block text-xs font-semibold text-stone-700 mb-1">Judul Buku *</label>
                <input
                  type="text"
                  required
                  value={phyFormTitle}
                  onChange={(e) => setPhyFormTitle(e.target.value)}
                  placeholder="Judul buku fisik"
                  className="w-full px-3 py-2 text-xs border border-stone-300 rounded-lg"
                />
              </div>

              <div>
                <label className="block text-xs font-semibold text-stone-700 mb-1">Penulis *</label>
                <input
                  type="text"
                  required
                  value={phyFormAuthor}
                  onChange={(e) => setPhyFormAuthor(e.target.value)}
                  placeholder="Nama penulis"
                  className="w-full px-3 py-2 text-xs border border-stone-300 rounded-lg"
                />
              </div>

              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label className="block text-xs font-semibold text-stone-700 mb-1">Kode Rak</label>
                  <input
                    type="text"
                    value={phyFormShelf}
                    onChange={(e) => setPhyFormShelf(e.target.value)}
                    placeholder="Contoh: RAK-TEK-01"
                    className="w-full px-3 py-2 text-xs font-mono uppercase border border-stone-300 rounded-lg"
                  />
                </div>
                <div>
                  <label className="block text-xs font-semibold text-stone-700 mb-1">ISBN</label>
                  <input
                    type="text"
                    value={phyFormIsbn}
                    onChange={(e) => setPhyFormIsbn(e.target.value)}
                    placeholder="978-..."
                    className="w-full px-3 py-2 text-xs font-mono border border-stone-300 rounded-lg"
                  />
                </div>
              </div>

              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label className="block text-xs font-semibold text-stone-700 mb-1">Total Eksemplar</label>
                  <input
                    type="number"
                    min={1}
                    max={100}
                    value={phyFormTotal}
                    onChange={(e) => setPhyFormTotal(Number(e.target.value) || 1)}
                    className="w-full px-3 py-2 text-xs font-mono border border-stone-300 rounded-lg"
                  />
                </div>
                <div>
                  <label className="block text-xs font-semibold text-stone-700 mb-1">Stok Tersedia</label>
                  <input
                    type="number"
                    min={0}
                    max={phyFormTotal}
                    value={phyFormAvail}
                    onChange={(e) => setPhyFormAvail(Number(e.target.value) || 0)}
                    className="w-full px-3 py-2 text-xs font-mono border border-stone-300 rounded-lg"
                  />
                </div>
              </div>

              {phyFormError && (
                <p className="text-xs text-rose-700 bg-rose-50 border border-rose-200 rounded-lg p-2.5">
                  {phyFormError}
                </p>
              )}

              <div className="flex items-center justify-end gap-2.5 pt-2">
                <button
                  type="button"
                  onClick={() => setPhysicalModalOpen(false)}
                  className="px-4 py-2 text-xs font-semibold text-stone-700 hover:bg-stone-100 rounded-lg cursor-pointer"
                >
                  Batal
                </button>
                <button
                  type="submit"
                  disabled={phyFormSubmitting}
                  className="px-5 py-2 text-xs font-bold rounded-lg bg-teal-800 hover:bg-teal-900 text-white disabled:opacity-50 cursor-pointer"
                >
                  {phyFormSubmitting ? 'Menyimpan...' : 'Simpan Data Fisik'}
                </button>
              </div>
            </form>
          </div>
        </div>
      )}

      {/* ======================= MODAL: REGISTER MEMBER ======================= */}
      {userModalOpen && (
        <div className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-slate-950/40 backdrop-blur-xs">
          <div className="bg-white border border-stone-200 rounded-2xl shadow-xl w-full max-w-md p-6 space-y-4">
            <div className="flex items-center justify-between border-b border-stone-200 pb-3">
              <h3 className="text-sm font-bold text-stone-900">Daftarkan Anggota Baru</h3>
              <button
                type="button"
                onClick={() => setUserModalOpen(false)}
                className="p-1 text-stone-400 hover:text-stone-900 rounded cursor-pointer"
              >
                <X className="w-4 h-4" />
              </button>
            </div>

            <form onSubmit={handleUserFormSubmit} className="space-y-3.5">
              <div>
                <label className="block text-xs font-semibold text-stone-700 mb-1">Nama Lengkap *</label>
                <input
                  type="text"
                  required
                  value={userFormName}
                  onChange={(e) => setUserFormName(e.target.value)}
                  placeholder="Contoh: Muhammad Farhan"
                  className="w-full px-3 py-2 text-xs border border-stone-300 rounded-lg"
                />
              </div>

              <div>
                <label className="block text-xs font-semibold text-stone-700 mb-1">Alamat Email *</label>
                <input
                  type="email"
                  required
                  value={userFormEmail}
                  onChange={(e) => setUserFormEmail(e.target.value)}
                  placeholder="farhan@sekolah.sch.id"
                  className="w-full px-3 py-2 text-xs border border-stone-300 rounded-lg"
                />
              </div>

              <div>
                <label className="block text-xs font-semibold text-stone-700 mb-1">
                  Nomor Identitas (NIS / NIM / NIP)
                </label>
                <input
                  type="text"
                  value={userFormLmsId}
                  onChange={(e) => setUserFormLmsId(e.target.value)}
                  placeholder="NIS-2026-088"
                  className="w-full px-3 py-2 text-xs font-mono border border-stone-300 rounded-lg"
                />
              </div>

              <div>
                <label className="block text-xs font-semibold text-stone-700 mb-1">Peran Anggota</label>
                <select
                  value={userFormRole}
                  onChange={(e) => setUserFormRole(e.target.value as any)}
                  className="w-full px-3 py-2 text-xs bg-white border border-stone-300 rounded-lg"
                >
                  <option value="member">Anggota (Siswa / Mahasiswa / Guru)</option>
                  <option value="librarian">Pustakawan</option>
                  <option value="admin">Administrator</option>
                </select>
              </div>

              {userFormError && (
                <p className="text-xs text-rose-700 bg-rose-50 border border-rose-200 rounded-lg p-2.5">
                  {userFormError}
                </p>
              )}

              <div className="flex items-center justify-end gap-2.5 pt-2">
                <button
                  type="button"
                  onClick={() => setUserModalOpen(false)}
                  className="px-4 py-2 text-xs font-semibold text-stone-700 hover:bg-stone-100 rounded-lg cursor-pointer"
                >
                  Batal
                </button>
                <button
                  type="submit"
                  disabled={userFormSubmitting}
                  className="px-5 py-2 text-xs font-bold rounded-lg bg-teal-800 hover:bg-teal-900 text-white disabled:opacity-50 cursor-pointer"
                >
                  {userFormSubmitting ? 'Mendaftarkan...' : 'Daftarkan Anggota'}
                </button>
              </div>
            </form>
          </div>
        </div>
      )}

      {/* ======================= MODAL: RESET SELURUH DATA (DOUBLE PASSWORD) ======================= */}
      {resetModalOpen && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-slate-950/55 backdrop-blur-xs"
          data-testid="reset-system-modal"
          role="dialog"
          aria-modal="true"
          aria-labelledby="reset-system-title"
        >
          <div className="bg-white border border-rose-200 rounded-2xl shadow-2xl w-full max-w-md p-6 space-y-4">
            <div className="flex items-start justify-between gap-3 border-b border-rose-100 pb-3">
              <div className="flex items-center gap-2.5">
                <div className="p-2 rounded-xl bg-rose-100 text-rose-700">
                  <AlertTriangle className="w-5 h-5" />
                </div>
                <div>
                  <h3 id="reset-system-title" className="text-sm font-bold text-rose-950">
                    Reset Seluruh Data Sistem
                  </h3>
                  <p className="text-[11px] text-rose-700">
                    Tindakan permanen · Hanya akun Super Admin yang dipertahankan
                  </p>
                </div>
              </div>
              <button
                type="button"
                onClick={() => setResetModalOpen(false)}
                className="p-1 text-stone-400 hover:text-stone-900 rounded cursor-pointer"
                aria-label="Tutup modal reset"
              >
                <X className="w-4 h-4" />
              </button>
            </div>

            <p className="text-xs text-stone-700 leading-relaxed">
              Seluruh buku digital, buku fisik, peminjaman, reservasi, anggota, dan log aktivitas akan dihapus permanen. Masukkan <strong>password Admin dua kali</strong> secara berurutan untuk konfirmasi.
            </p>

            <form onSubmit={handleResetSystemSubmit} className="space-y-3.5">
              <div>
                <label htmlFor="reset-password-one" className="block text-xs font-semibold text-stone-800 mb-1">
                  1. Password Admin Saat Ini
                </label>
                <input
                  id="reset-password-one"
                  type="password"
                  required
                  value={resetPassOne}
                  onChange={(e) => setResetPassOne(e.target.value)}
                  placeholder="Masukkan password Admin"
                  className="w-full px-3 py-2 text-xs border border-stone-300 rounded-lg focus:outline-none focus-visible:ring-2 focus-visible:ring-rose-500"
                />
              </div>

              <div>
                <label htmlFor="reset-password-two" className="block text-xs font-semibold text-stone-800 mb-1">
                  2. Konfirmasi Password yang Sama
                </label>
                <input
                  id="reset-password-two"
                  type="password"
                  required
                  value={resetPassTwo}
                  onChange={(e) => setResetPassTwo(e.target.value)}
                  placeholder="Ketik ulang password Admin"
                  className="w-full px-3 py-2 text-xs border border-stone-300 rounded-lg focus:outline-none focus-visible:ring-2 focus-visible:ring-rose-500"
                />
              </div>

              {resetError && (
                <p
                  role="alert"
                  data-testid="reset-error-alert"
                  className="text-xs font-medium text-rose-800 bg-rose-50 border border-rose-200 rounded-lg p-2.5"
                >
                  {resetError}
                </p>
              )}

              <div className="flex items-center justify-end gap-2.5 pt-2">
                <button
                  type="button"
                  onClick={() => setResetModalOpen(false)}
                  className="px-4 py-2 text-xs font-semibold text-stone-700 hover:bg-stone-100 rounded-lg cursor-pointer"
                >
                  Batal
                </button>
                <button
                  type="submit"
                  disabled={resetSubmitting}
                  data-testid="confirm-reset-submit"
                  className="px-4 py-2 text-xs font-bold rounded-lg bg-rose-600 hover:bg-rose-700 text-white disabled:opacity-50 cursor-pointer shadow-xs"
                >
                  {resetSubmitting ? 'Mereset Data...' : 'Konfirmasi & Reset Data'}
                </button>
              </div>
            </form>
          </div>
        </div>
      )}
    </div>
  );
}
