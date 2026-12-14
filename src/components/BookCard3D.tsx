import { useState, type PointerEvent } from 'react';
import { BookOpen } from 'lucide-react';
import type { DigitalBook } from '../lib/libraryLogic';

interface BookCard3DProps {
  book: DigitalBook;
  onSelect: (book: DigitalBook) => void;
  isForceOpen?: boolean;
  sizeVariant?: 'shelf' | 'spotlight';
  onHoverChange?: (hovering: boolean) => void;
}

export function BookCard3D({
  book,
  onSelect,
  isForceOpen = false,
  sizeVariant = 'shelf',
  onHoverChange,
}: BookCard3DProps) {
  const [isHovered, setIsHovered] = useState(false);

  const isOpen = isHovered || isForceOpen;
  const excerpt =
    (book.pages && book.pages[0]) ||
    book.synopsis ||
    'Edisi digital siap dibaca dalam tampilan Flipbook interaktif.';

  function handlePointerEnter(e: PointerEvent<HTMLButtonElement>) {
    if (e.pointerType !== 'touch') {
      setIsHovered(true);
      onHoverChange?.(true);
    }
  }

  function handlePointerLeave() {
    setIsHovered(false);
    onHoverChange?.(false);
  }

  const widthClass =
    sizeVariant === 'spotlight'
      ? 'w-[120px] sm:w-[136px] md:w-[144px]'
      : 'w-full max-w-[clamp(112px,10.2vw,146px)]';

  return (
    <div
      className={`flex flex-col items-center w-full relative transition-all ${
        isOpen ? 'z-30' : 'z-0'
      }`}
    >
      <button
        type="button"
        onClick={() => onSelect(book)}
        onPointerEnter={handlePointerEnter}
        onPointerLeave={handlePointerLeave}
        onFocus={() => setIsHovered(true)}
        onBlur={() => setIsHovered(false)}
        data-book-id={book.id}
        data-book-open={isOpen ? 'true' : 'false'}
        aria-label={`Buka buku ${book.title} oleh ${book.author}`}
        className={`group relative ${widthClass} mx-auto text-left focus:outline-none focus-visible:ring-2 focus-visible:ring-amber-200 rounded-r-md cursor-pointer select-none`}
        style={{ perspective: '1000px' }}
      >
        <div
          className="relative aspect-[3/4] w-full transition-transform duration-1000 ease-[cubic-bezier(0.25,1,0.5,1)]"
          style={{
            transformStyle: 'preserve-3d',
            transform: isOpen
              ? 'translateY(-6px) translateX(24%) scale(0.98)'
              : 'translateY(0px) translateX(0px) scale(1)',
          }}
        >
          {/* Base Layer: Back hardcover + Open Right Page */}
          <div
            className="absolute inset-0 rounded-r-md rounded-l-[3px] book-contact-shadow overflow-hidden flex flex-col justify-between p-3 border-r-[3px] border-stone-300"
            style={{
              zIndex: 1,
              transform: 'translateZ(0px)',
              backgroundColor: '#FAF5E8',
              boxShadow: isOpen
                ? '14px 18px 28px -6px rgba(36, 18, 4, 0.52), inset 10px 0 18px -8px rgba(84, 52, 22, 0.28)'
                : '8px 14px 22px -4px rgba(44, 22, 6, 0.46)',
            }}
          >
            <div
              className={`w-full h-full flex flex-col justify-between transition-opacity duration-200 ${
                isOpen ? 'opacity-100' : 'opacity-0'
              }`}
            >
              {/* Spine crease shadow */}
              <div
                aria-hidden="true"
                className="pointer-events-none absolute inset-y-0 left-0 w-4 bg-gradient-to-r from-stone-800/20 via-stone-500/5 to-transparent"
              />

              {/* Right page stack ridges */}
              <div
                aria-hidden="true"
                className="pointer-events-none absolute inset-y-1 right-0 w-1.5 bg-gradient-to-l from-stone-400/35 to-transparent"
              />

              <div className="relative z-10 pl-3.5 flex items-center justify-between text-[9px] font-mono text-stone-500">
                <span className="truncate font-semibold text-[#8C4A19]">{book.genre}</span>
                <span>{(book.language || 'id').toUpperCase()}</span>
              </div>

              <div className="relative z-10 pl-3.5 my-auto space-y-1.5">
                <h4 className="font-serif text-xs font-bold text-stone-900 leading-snug line-clamp-2">
                  {book.title}
                </h4>
                <p className="text-[10px] font-medium text-stone-600 truncate">{book.author}</p>
                <div className="pt-1 border-t border-stone-200/80">
                  <p className="text-[9.5px] leading-relaxed text-stone-700 line-clamp-4">
                    {excerpt}
                  </p>
                </div>
              </div>

              <div className="relative z-10 pl-3.5 pt-1.5 border-t border-stone-200/80 flex items-center justify-between text-[9.5px] font-semibold text-[#8C4A19]">
                <span className="inline-flex items-center gap-1">
                  <BookOpen className="w-3 h-3" />
                  <span>Baca</span>
                </span>
                <span className="tabular-nums text-stone-500">{book.totalPages} hlm</span>
              </div>
            </div>
          </div>

          {/* Middle Fanning Leaf near spine crease */}
          <div
            aria-hidden="true"
            className={`pointer-events-none absolute inset-y-[2px] left-[2px] right-[2px] rounded-r-sm bg-gradient-to-r from-[#EFE8D6] via-[#FAF6EB] to-[#F3ECDA] border border-stone-300/60 transition-all duration-1000 ease-[cubic-bezier(0.25,1,0.5,1)] ${
              isOpen ? 'book-open-flutter opacity-100' : 'opacity-0'
            }`}
            style={{
              zIndex: 2,
              transformOrigin: 'left center',
              transform: isOpen
                ? 'translateZ(1px) rotateY(-96deg)'
                : 'translateZ(0px) rotateY(0deg)',
              backfaceVisibility: 'hidden',
            }}
          />

          {/* Hinged Front Cover */}
          <div
            className="absolute inset-0 transition-transform duration-1000 ease-[cubic-bezier(0.25,1,0.5,1)]"
            style={{
              zIndex: 10,
              transformOrigin: 'left center',
              transformStyle: 'preserve-3d',
              transform: isOpen
                ? 'translateZ(4px) rotateY(-124deg)'
                : 'translateZ(3px) rotateY(0deg)',
            }}
          >
            {/* Outer Cover Face — clean, zero floating stickers or text clutter */}
            <div
              className="absolute inset-0 rounded-r-md rounded-l-[3px] overflow-hidden bg-stone-900 border border-black/20"
              style={{ backfaceVisibility: 'hidden', transform: 'translateZ(1px)' }}
            >
              {/* Left spine crease highlight */}
              <div
                aria-hidden="true"
                className="pointer-events-none absolute inset-y-0 left-0 w-3 z-20 bg-gradient-to-r from-black/38 via-white/18 to-transparent"
              />

              {/* Subtle paper sheen */}
              <div
                aria-hidden="true"
                className="pointer-events-none absolute inset-0 z-20 bg-gradient-to-tr from-transparent via-white/8 to-white/20"
              />

              {book.coverUrl ? (
                <img
                  src={book.coverUrl}
                  alt={book.title}
                  referrerPolicy="no-referrer"
                  className="w-full h-full object-cover"
                />
              ) : (
                <div
                  className="w-full h-full flex flex-col justify-between p-3 text-white relative"
                  style={{
                    background: `linear-gradient(155deg, ${book.accentColor} 0%, #1C1917 100%)`,
                  }}
                >
                  <div className="border border-white/25 rounded-sm h-full p-2.5 flex flex-col justify-between">
                    <span className="text-[9.5px] tracking-wider text-amber-200/90 font-medium truncate">
                      {book.genre}
                    </span>
                    <div className="my-auto space-y-1.5">
                      <h3 className="font-serif text-[13px] font-semibold leading-snug text-white line-clamp-3">
                        {book.title}
                      </h3>
                      <p className="text-[10.5px] text-stone-200/85 truncate">{book.author}</p>
                    </div>
                    <span className="text-[9px] text-stone-300/80 font-mono tabular-nums">
                      {book.publishedYear}
                    </span>
                  </div>
                </div>
              )}
            </div>

            {/* Inner Cover Reverse */}
            <div
              aria-hidden="true"
              className="absolute inset-0 rounded-l-md rounded-r-[3px] bg-[#EFE5D1] border border-stone-400/50 p-3 flex flex-col justify-between"
              style={{
                backfaceVisibility: 'hidden',
                transform: 'rotateY(180deg) translateZ(1px)',
                boxShadow: 'inset -8px 0 16px -6px rgba(68, 42, 18, 0.25)',
              }}
            >
              <div className="h-full border border-[#C8B89E]/70 rounded-xs p-2 flex flex-col justify-between">
                <span className="text-[8.5px] font-mono uppercase tracking-wider text-stone-500">
                  Ex Libris
                </span>
                <div className="text-center">
                  <p className="font-serif text-[10px] font-semibold text-stone-700 line-clamp-2">
                    {book.title}
                  </p>
                </div>
                <span className="text-[8.5px] font-mono text-stone-500 text-right">
                  {book.publishedYear}
                </span>
              </div>
            </div>
          </div>
        </div>
      </button>
    </div>
  );
}
