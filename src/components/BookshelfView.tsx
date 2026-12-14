import { useEffect, useRef, useState } from 'react';
import {
  ArrowUpDown,
  BookOpen,
  ChevronLeft,
  ChevronRight,
  Globe2,
  Search,
  X,
} from 'lucide-react';
import {
  IDLE_RANDOM_BOOK_DELAY_MS,
  IDLE_RANDOM_BOOK_OPEN_DURATION_MS,
  isTouchOrTabletEnvironment,
  pickRandomBookId,
  type DigitalBook,
} from '../lib/libraryLogic';
import { BookCard3D } from './BookCard3D';

interface BookshelfViewProps {
  books: DigitalBook[];
  loading: boolean;
  error: string | null;
  searchQuery: string;
  selectedGenre: string;
  selectedLanguage: string;
  selectedLetter: string;
  sortOrder: 'featured' | 'az' | 'za' | 'year';
  page: number;
  totalPages: number;
  totalBooks: number;
  isReaderOpen?: boolean;
  showFilterBar?: boolean;
  onCloseFilterBar?: () => void;
  onChangeSearch: (query: string) => void;
  onSelectGenre: (genre: string) => void;
  onSelectLanguage: (lang: string) => void;
  onSelectLetter: (letter: string) => void;
  onChangeSort: (sort: 'featured' | 'az' | 'za' | 'year') => void;
  onChangePage: (page: number) => void;
  onOpenBook: (book: DigitalBook) => void;
  onResetFilters: () => void;
  onOpenStaffPortal?: () => void;
}

const GENRES = ['Semua', 'Fiksi', 'Sains', 'Sejarah', 'Teknologi', 'Sastra', 'Arsitektur'];
const LANGUAGES = [
  { value: 'Semua', label: 'Semua Bahasa' },
  { value: 'id', label: 'Indonesia (ID)' },
  { value: 'en', label: 'Inggris (EN)' },
];
const ALPHABET = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ'.split('');

function chunkIntoRows<T>(items: T[], size: number): T[][] {
  const rows: T[][] = [];
  for (let i = 0; i < items.length; i += size) {
    rows.push(items.slice(i, i + size));
  }
  return rows;
}

export function BookshelfView({
  books,
  loading,
  error,
  searchQuery,
  selectedGenre,
  selectedLanguage,
  selectedLetter,
  sortOrder,
  page,
  totalPages,
  totalBooks,
  isReaderOpen = false,
  showFilterBar = false,
  onCloseFilterBar,
  onChangeSearch,
  onSelectGenre,
  onSelectLanguage,
  onSelectLetter,
  onChangeSort,
  onChangePage,
  onOpenBook,
  onResetFilters,
  onOpenStaffPortal,
}: BookshelfViewProps) {
  const [autoOpenBookId, setAutoOpenBookId] = useState<string | null>(null);
  const [isManualHover, setIsManualHover] = useState(false);
  const lastAutoBookIdRef = useRef<string | null>(null);

  // Auto-Showcase Interval 5 Detik:
  // Memicu satu buku terbuka secara otomatis setiap 5 detik sekali secara bergantian.
  // Jika pengguna melakukan hover manual, hentikan sementara timer otomatis ini.
  useEffect(() => {
    if (loading || isReaderOpen || books.length === 0 || isManualHover) {
      if (isManualHover) {
        setAutoOpenBookId(null);
      }
      return;
    }

    let idleTimer: ReturnType<typeof setTimeout> | null = null;
    let closeTimer: ReturnType<typeof setTimeout> | null = null;
    let cancelled = false;

    const scheduleNextDemo = () => {
      if (cancelled) return;
      idleTimer = setTimeout(() => {
        if (cancelled) return;
        const chosenId = pickRandomBookId(books, lastAutoBookIdRef.current);
        if (!chosenId) return;
        lastAutoBookIdRef.current = chosenId;
        setAutoOpenBookId(chosenId);

        closeTimer = setTimeout(() => {
          if (cancelled) return;
          setAutoOpenBookId(null);
          scheduleNextDemo();
        }, IDLE_RANDOM_BOOK_OPEN_DURATION_MS);
      }, IDLE_RANDOM_BOOK_DELAY_MS);
    };

    scheduleNextDemo();

    return () => {
      cancelled = true;
      if (idleTimer) clearTimeout(idleTimer);
      if (closeTimer) clearTimeout(closeTimer);
    };
  }, [books, loading, isReaderOpen, isManualHover]);

  const hasActiveFilter =
    selectedGenre !== 'Semua' ||
    selectedLanguage !== 'Semua' ||
    selectedLetter !== '' ||
    Boolean(searchQuery.trim());

  const isDefaultShowcase = page === 1 && !hasActiveFilter;
  const filterBarVisible = showFilterBar || hasActiveFilter;

  const featuredBook = books[0] ?? null;
  const recommendedRow = books.slice(1, 6);
  const latestRow = books.slice(6, 11);
  const shelfRows = chunkIntoRows(books, 5);

  return (
    <section
      className="w-full flex-1 flex flex-col justify-between px-[clamp(1rem,3.5vw,3.75rem)] py-[clamp(0.5rem,1.2vh,1rem)]"
      aria-label="Rak Buku Digital"
    >
      <div className="w-full space-y-[clamp(0.75rem,1.6vh,1.25rem)]">
        {/* Mobile Search Input (< sm) */}
        <div className="sm:hidden relative">
          <Search className="w-3.5 h-3.5 text-stone-500 absolute left-3.5 top-1/2 -translate-y-1/2 pointer-events-none" />
          <input
            type="search"
            aria-label="Cari buku mobile"
            placeholder="Cari judul atau penulis..."
            value={searchQuery}
            onChange={(e) => onChangeSearch(e.target.value)}
            className="w-full pl-9 pr-4 py-2.5 text-xs bg-white/95 border border-white/70 rounded-full shadow-xs text-stone-900 placeholder:text-stone-500 focus:outline-none focus-visible:ring-2 focus-visible:ring-amber-300"
          />
        </div>

        {/* Clean Hero Featured Book Spotlight Card (Matches Reference Composition) */}
        {featuredBook && !loading && !error && !hasActiveFilter && (
          <div
            data-testid="hero-spotlight-card"
            className="wood-glass-spotlight w-full rounded-3xl px-[clamp(1.25rem,3vw,2.5rem)] py-[clamp(0.85rem,1.5vh,1.25rem)]"
          >
            <div className="grid grid-cols-1 md:grid-cols-[1.5fr_auto] gap-4 md:gap-10 items-center">
              <div className="min-w-0 space-y-1.5">
                <p className="text-xs font-semibold tracking-wide text-[#2D4A32]">
                  Buku Unggulan
                </p>
                <h1 className="font-serif text-[clamp(1.35rem,2.4vw,2.1rem)] font-bold text-[#1F1206] leading-tight text-balance">
                  {featuredBook.title}
                </h1>
                <p className="text-[clamp(0.9rem,1.2vw,1.05rem)] font-medium text-[#4A2F17]">
                  {featuredBook.author}
                </p>
                <p className="text-xs sm:text-sm text-[#3A2411]/90 leading-relaxed max-w-2xl line-clamp-2">
                  {featuredBook.synopsis}
                </p>

                <div className="pt-1.5 flex flex-wrap items-center gap-3 text-xs text-[#3D2814]">
                  <span className="font-medium">{featuredBook.genre}</span>
                  <span aria-hidden="true">·</span>
                  <span className="tabular-nums">{featuredBook.totalPages} halaman</span>
                  <span aria-hidden="true">·</span>
                  <span className="font-semibold text-[#1E5631]">Tersedia</span>
                </div>

                <div className="pt-1.5">
                  <button
                    type="button"
                    onClick={() => onOpenBook(featuredBook)}
                    className="inline-flex items-center gap-2 px-5 py-2.5 rounded-xl bg-[#2A1809] text-amber-50 hover:bg-[#1B0F05] text-xs font-semibold shadow-sm transition-colors cursor-pointer whitespace-nowrap"
                  >
                    <BookOpen className="w-3.5 h-3.5" />
                    <span>Baca Sekarang</span>
                  </button>
                </div>
              </div>

              <div className="flex flex-col items-center justify-center shrink-0 md:pl-10">
                <BookCard3D
                  book={featuredBook}
                  onSelect={onOpenBook}
                  sizeVariant="spotlight"
                  onHoverChange={setIsManualHover}
                />
                <span className="mt-2 text-[11px] font-semibold text-[#1E5631]">
                  Tersedia
                </span>
              </div>
            </div>
          </div>
        )}

        {/* Filter Bar — shown cleanly only when user clicks Kategori or searches/filters */}
        {filterBarVisible && (
          <div
            id="katalog-filter-bar"
            className="rounded-2xl bg-[#FAF2E4]/88 backdrop-blur-md border border-white/65 px-4 py-3 shadow-sm space-y-2.5"
          >
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div
                className="flex items-center gap-1.5 overflow-x-auto no-scrollbar py-0.5"
                role="tablist"
                aria-label="Filter Genre"
              >
                {GENRES.map((genre) => {
                  const active = selectedGenre === genre;
                  return (
                    <button
                      key={genre}
                      type="button"
                      role="tab"
                      aria-selected={active}
                      onClick={() => onSelectGenre(genre)}
                      className={`px-3.5 py-1.5 text-xs font-semibold rounded-lg transition-colors whitespace-nowrap shrink-0 cursor-pointer ${
                        active
                          ? 'bg-[#2A1809] text-amber-50 shadow-xs'
                          : 'bg-white/80 text-[#3D2714] hover:bg-white'
                      }`}
                    >
                      {genre}
                    </button>
                  );
                })}
              </div>

              <div className="flex flex-wrap items-center gap-2 shrink-0">
                <span className="text-xs font-medium text-[#4A2F17] tabular-nums mr-1">
                  {totalBooks} judul
                </span>

                <div className="relative flex items-center">
                  <Globe2 className="w-3.5 h-3.5 text-[#5D3E22] absolute left-2.5 pointer-events-none" />
                  <select
                    aria-label="Filter bahasa buku"
                    value={selectedLanguage}
                    onChange={(e) => onSelectLanguage(e.target.value)}
                    className="pl-8 pr-3 py-1.5 text-xs font-medium bg-white/95 border border-stone-300/70 rounded-lg text-stone-900 focus:outline-none focus-visible:ring-2 focus-visible:ring-[#8C4A19]"
                  >
                    {LANGUAGES.map((lang) => (
                      <option key={lang.value} value={lang.value}>
                        {lang.label}
                      </option>
                    ))}
                  </select>
                </div>

                <label htmlFor="sort-select" className="sr-only">
                  Urutkan buku
                </label>
                <div className="relative flex items-center">
                  <ArrowUpDown className="w-3.5 h-3.5 text-[#5D3E22] absolute left-2.5 pointer-events-none" />
                  <select
                    id="sort-select"
                    value={sortOrder}
                    onChange={(e) =>
                      onChangeSort(e.target.value as 'featured' | 'az' | 'za' | 'year')
                    }
                    className="pl-8 pr-3 py-1.5 text-xs font-medium bg-white/95 border border-stone-300/70 rounded-lg text-stone-900 focus:outline-none focus-visible:ring-2 focus-visible:ring-[#8C4A19]"
                  >
                    <option value="featured">Unggulan</option>
                    <option value="az">Urutan A - Z</option>
                    <option value="za">Urutan Z - A</option>
                    <option value="year">Tahun Terbaru</option>
                  </select>
                </div>

                {hasActiveFilter && (
                  <button
                    type="button"
                    onClick={onResetFilters}
                    className="px-3 py-1.5 text-xs font-semibold rounded-lg bg-amber-100 text-[#4A2F17] hover:bg-amber-200 cursor-pointer"
                  >
                    Reset
                  </button>
                )}

                {onCloseFilterBar && (
                  <button
                    type="button"
                    onClick={onCloseFilterBar}
                    aria-label="Tutup panel kategori"
                    className="p-1.5 rounded-lg bg-white/80 text-[#3D2714] hover:bg-white cursor-pointer"
                  >
                    <X className="w-3.5 h-3.5" />
                  </button>
                )}
              </div>
            </div>

            <div className="pt-2 border-t border-stone-300/50 flex items-center gap-1 overflow-x-auto no-scrollbar">
              <button
                type="button"
                onClick={() => onSelectLetter('')}
                className={`px-2.5 py-1 text-xs font-semibold rounded transition-colors shrink-0 cursor-pointer ${
                  selectedLetter === ''
                    ? 'bg-[#2A1809] text-amber-50'
                    : 'text-[#4A2F17] hover:bg-white/75'
                }`}
              >
                Semua
              </button>
              {ALPHABET.map((letter) => {
                const active = selectedLetter === letter;
                return (
                  <button
                    key={letter}
                    type="button"
                    onClick={() => onSelectLetter(active ? '' : letter)}
                    className={`w-7 h-7 flex items-center justify-center text-xs font-semibold rounded transition-colors shrink-0 cursor-pointer ${
                      active
                        ? 'bg-[#2A1809] text-amber-50'
                        : 'text-[#3D2714] hover:bg-white/75'
                    }`}
                  >
                    {letter}
                  </button>
                );
              })}
            </div>
          </div>
        )}

        {/* Wooden Virtual Bookshelves */}
        <div className="space-y-[clamp(0.85rem,1.8vh,1.4rem)]" data-testid="wooden-bookshelf">
          {loading ? (
            <div
              className="space-y-6"
              data-testid="bookshelf-skeleton"
              aria-busy="true"
              aria-label="Memuat rak buku digital"
            >
              {[0, 1].map((rowIdx) => (
                <div key={rowIdx} className="space-y-3">
                  <div className="h-5 w-36 rounded skeleton-shimmer" />
                  <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 gap-[clamp(1rem,2.4vw,2.5rem)] items-end">
                    {Array.from({ length: 5 }).map((_, colIdx) => (
                      <div
                        key={colIdx}
                        className="w-full max-w-[clamp(124px,11.5vw,166px)] mx-auto aspect-[3/4] rounded-r-md rounded-l-[3px] skeleton-shimmer border border-white/40 p-3 flex flex-col justify-between"
                      >
                        <div className="h-3 w-10 rounded bg-white/60" />
                        <div className="space-y-2">
                          <div className="h-3.5 w-4/5 rounded bg-white/60" />
                          <div className="h-2.5 w-3/5 rounded bg-white/50" />
                        </div>
                      </div>
                    ))}
                  </div>
                  <div aria-hidden="true" className="wood-shelf-ledge w-full rounded-sm" />
                </div>
              ))}
            </div>
          ) : error ? (
            <div className="wood-glass-spotlight rounded-2xl p-8 text-center">
              <p className="text-sm font-semibold text-rose-900">{error}</p>
              <button
                type="button"
                onClick={onResetFilters}
                className="mt-4 px-4 py-2 text-xs font-semibold bg-[#2A1809] text-amber-50 rounded-lg cursor-pointer"
              >
                Muat Ulang Katalog
              </button>
            </div>
          ) : books.length === 0 ? (
            <div className="wood-glass-spotlight rounded-2xl p-10 text-center" data-testid="empty-bookshelf-state">
              <h3 className="font-serif text-lg font-bold text-[#1F1206]">
                {hasActiveFilter ? 'Tidak ada buku pada filter ini' : 'Rak Perpustakaan Masih Kosong'}
              </h3>
              <p className="text-xs text-[#4A2F17] mt-1.5 max-w-md mx-auto">
                {hasActiveFilter
                  ? 'Coba pilih kategori lain atau hapus kata kunci untuk melihat koleksi lengkap.'
                  : 'Database bersih tanpa data contoh. Masuk ke Panel Pengelola untuk menambahkan e-book atau mengimpor katalog digital.'}
              </p>
              {hasActiveFilter ? (
                <button
                  type="button"
                  onClick={onResetFilters}
                  className="mt-4 px-4 py-2 text-xs font-semibold bg-[#2A1809] text-amber-50 rounded-lg hover:bg-[#1B0F05] cursor-pointer"
                >
                  Tampilkan Semua Buku
                </button>
              ) : onOpenStaffPortal ? (
                <button
                  type="button"
                  onClick={onOpenStaffPortal}
                  className="mt-4 px-5 py-2.5 text-xs font-semibold bg-[#2A1809] text-amber-50 rounded-lg hover:bg-[#1B0F05] cursor-pointer shadow-xs"
                >
                  Buka Panel Pengelola
                </button>
              ) : null}
            </div>
          ) : isDefaultShowcase && latestRow.length > 0 ? (
            <>
              {/* Section 1: Rekomendasi */}
              <div id="rak-rekomendasi" className="space-y-2">
                <h2 className="font-sans text-[clamp(1rem,1.35vw,1.25rem)] font-semibold text-white drop-shadow-[0_1px_3px_rgba(44,22,4,0.6)]">
                  Rekomendasi
                </h2>

                <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 gap-[clamp(1rem,2.4vw,2.5rem)] items-end">
                  {recommendedRow.map((book) => (
                    <BookCard3D
                      key={book.id}
                      book={book}
                      onSelect={onOpenBook}
                      isForceOpen={autoOpenBookId === book.id}
                      onHoverChange={setIsManualHover}
                    />
                  ))}
                </div>
                <div aria-hidden="true" className="wood-shelf-ledge w-full rounded-sm" />
              </div>

              {/* Section 2: Koleksi Terbaru */}
              <div id="rak-koleksi" className="space-y-2">
                <h2 className="font-sans text-[clamp(1rem,1.35vw,1.25rem)] font-semibold text-white drop-shadow-[0_1px_3px_rgba(44,22,4,0.6)]">
                  Koleksi Terbaru
                </h2>

                <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 gap-[clamp(1rem,2.4vw,2.5rem)] items-end">
                  {latestRow.map((book) => (
                    <BookCard3D
                      key={book.id}
                      book={book}
                      onSelect={onOpenBook}
                      isForceOpen={autoOpenBookId === book.id}
                      onHoverChange={setIsManualHover}
                    />
                  ))}
                </div>
                <div aria-hidden="true" className="wood-shelf-ledge w-full rounded-sm" />
              </div>
            </>
          ) : (
            <div id="rak-koleksi" className="space-y-6">
              <div className="flex items-baseline justify-between">
                <h2 className="font-sans text-[clamp(1.05rem,1.5vw,1.35rem)] font-semibold text-white drop-shadow-[0_1px_3px_rgba(44,22,4,0.6)]">
                  Koleksi Perpustakaan ({totalBooks})
                </h2>
              </div>
              {shelfRows.map((row, rowIndex) => (
                <div key={rowIndex} className="space-y-3">
                  <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 gap-[clamp(1rem,2.4vw,2.5rem)] items-end">
                    {row.map((book) => (
                      <BookCard3D
                        key={book.id}
                        book={book}
                        onSelect={onOpenBook}
                        isForceOpen={autoOpenBookId === book.id}
                        onHoverChange={setIsManualHover}
                      />
                    ))}
                  </div>
                  <div aria-hidden="true" className="wood-shelf-ledge w-full rounded-sm" />
                </div>
              ))}
            </div>
          )}
        </div>
      </div>

      {/* Pagination */}
      {totalPages > 1 && (
        <nav
          aria-label="Navigasi halaman katalog"
          className="mt-6 pt-3 flex items-center justify-center gap-2"
        >
          <button
            type="button"
            disabled={page <= 1}
            onClick={() => onChangePage(page - 1)}
            aria-label="Halaman sebelumnya"
            className="p-2 rounded-lg bg-white/85 text-[#2A1809] hover:bg-white disabled:opacity-40 disabled:cursor-not-allowed cursor-pointer shadow-xs"
          >
            <ChevronLeft className="w-4 h-4" />
          </button>

          {Array.from({ length: totalPages }).map((_, idx) => {
            const p = idx + 1;
            const active = p === page;
            return (
              <button
                key={p}
                type="button"
                onClick={() => onChangePage(p)}
                aria-current={active ? 'page' : undefined}
                className={`w-8 h-8 rounded-lg text-xs font-semibold tabular-nums transition-colors cursor-pointer shadow-xs ${
                  active
                    ? 'bg-[#2A1809] text-amber-50'
                    : 'bg-white/85 text-[#2A1809] hover:bg-white'
                }`}
              >
                {p}
              </button>
            );
          })}

          <button
            type="button"
            disabled={page >= totalPages}
            onClick={() => onChangePage(page + 1)}
            className="inline-flex items-center gap-1 px-3 py-1.5 rounded-lg bg-white/85 text-xs font-semibold text-[#2A1809] hover:bg-white disabled:opacity-40 disabled:cursor-not-allowed cursor-pointer shadow-xs"
          >
            <span>Selanjutnya</span>
            <ChevronRight className="w-4 h-4" />
          </button>
        </nav>
      )}
    </section>
  );
}
