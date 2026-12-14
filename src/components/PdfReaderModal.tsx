import { useCallback, useEffect, useRef, useState, type PointerEvent } from 'react';
import {
  ArrowLeft,
  ChevronLeft,
  ChevronRight,
  ExternalLink,
  FileText,
  LayoutGrid,
  Mic,
  SlidersHorizontal,
  Volume2,
  VolumeX,
  ZoomIn,
  ZoomOut,
} from 'lucide-react';
import * as pdfjsLib from 'pdfjs-dist';
import type { PDFDocumentProxy } from 'pdfjs-dist';
import {
  computeCornerPeelGeometry,
  computeFluidReaderLayout,
  detectLanguageFromText,
  getMagazineBookSpread,
  splitTextForNaturalSpeech,
  type DigitalBook,
  type Point2D,
} from '../lib/libraryLogic';
import { ReadingAssessmentPanel } from './ReadingAssessmentPanel';
import libraryWoodBg from '../assets/images/library_wood_background_1796826279961.jpg';

pdfjsLib.GlobalWorkerOptions.workerSrc = new URL(
  'pdfjs-dist/build/pdf.worker.min.mjs',
  import.meta.url,
).toString();

export interface ReaderViewProps {
  book?: DigitalBook | null;
  bookId?: string | null;
  isEmbed?: boolean;
  onClose?: () => void;
}

interface PdfReaderModalProps {
  book: DigitalBook | null;
  onClose: () => void;
}

interface ActiveTurn {
  fromStep: number;
  toStep: number;
  direction: 'next' | 'prev';
  progress: number;
  corner: 'bottom' | 'top';
  customTip?: Point2D | null;
}

interface IndexTabSpec {
  label: string;
  color: string;
  targetSpread: number;
}

function getBookIndexTabs(totalSpreads: number): IndexTabSpec[] {
  return [
    { label: 'sampul', color: '#D7EFE1', targetSpread: 0 },
    { label: 'bagian 1', color: '#F6D9DF', targetSpread: Math.min(1, totalSpreads - 1) },
    { label: 'bagian 2', color: '#F9ECCB', targetSpread: Math.min(2, totalSpreads - 1) },
    { label: 'akhir', color: '#DBEAF8', targetSpread: Math.max(0, totalSpreads - 1) },
  ];
}

function drawCoverArtwork(
  ctx: CanvasRenderingContext2D,
  img: HTMLImageElement | null,
  fallbackColor: string,
  x: number,
  y: number,
  w: number,
  h: number,
  genre: string,
) {
  ctx.save();
  ctx.beginPath();
  ctx.rect(x, y, w, h);
  ctx.clip();
  if (img && img.complete && img.naturalWidth > 0) {
    const imgRatio = img.naturalWidth / img.naturalHeight;
    const boxRatio = w / h;
    let drawW = w;
    let drawH = h;
    let drawX = x;
    let drawY = y;
    if (imgRatio > boxRatio) {
      drawW = h * imgRatio;
      drawX = x - (drawW - w) / 2;
    } else {
      drawH = w / imgRatio;
      drawY = y - (drawH - h) / 2;
    }
    ctx.drawImage(img, drawX, drawY, drawW, drawH);
  } else {
    const grad = ctx.createLinearGradient(x, y, x + w, y + h);
    grad.addColorStop(0, fallbackColor || '#2F4858');
    grad.addColorStop(1, '#1E293B');
    ctx.fillStyle = grad;
    ctx.fillRect(x, y, w, h);

    ctx.fillStyle = 'rgba(255,255,255,0.12)';
    ctx.beginPath();
    ctx.arc(x + w * 0.78, y + h * 0.28, w * 0.24, 0, Math.PI * 2);
    ctx.fill();

    ctx.fillStyle = 'rgba(255,255,255,0.88)';
    ctx.font = '600 13px "Plus Jakarta Sans", sans-serif';
    ctx.fillText(genre.toUpperCase(), x + 26, y + 40);
  }
  ctx.restore();
}

function createCachedPageCanvas(
  book: DigitalBook,
  coverImg: HTMLImageElement | null,
  pageIndex: number | null,
  isCover: boolean,
  isLeftPage: boolean,
  pw: number,
  ph: number,
  dpr: number,
): HTMLCanvasElement {
  const off = document.createElement('canvas');
  off.width = Math.round(pw * dpr);
  off.height = Math.round(ph * dpr);
  const ctx = off.getContext('2d');
  if (!ctx) return off;

  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.fillStyle = '#FFFFFF';
  ctx.fillRect(0, 0, pw, ph);

  const scale = pw / 480;

  if (isCover) {
    drawCoverArtwork(ctx, coverImg, book.accentColor, 0, 0, pw, ph * 0.65, book.genre);
    ctx.fillStyle = '#EAE2D3';
    ctx.fillRect(0, ph * 0.65, pw, ph * 0.35);

    ctx.fillStyle = '#1C1917';
    ctx.font = `700 ${Math.round(22 * scale)}px "Fraunces", Georgia, serif`;
    const words = book.title.split(' ');
    let cy = ph * 0.65 + 42 * scale;
    let line = '';
    for (const tw of words) {
      const test = line ? `${line} ${tw}` : tw;
      if (ctx.measureText(test).width > pw - 56 * scale) {
        ctx.fillText(line, 28 * scale, cy);
        line = tw;
        cy += 26 * scale;
      } else {
        line = test;
      }
    }
    if (line) ctx.fillText(line, 28 * scale, cy);

    ctx.fillStyle = '#57534E';
    ctx.font = `500 ${Math.round(13 * scale)}px "Plus Jakarta Sans", sans-serif`;
    ctx.fillText(`${book.author} · ${book.publishedYear}`, 28 * scale, ph - 44 * scale);
    ctx.font = `500 ${Math.round(11 * scale)}px "JetBrains Mono", monospace`;
    ctx.fillText(`ISBN ${book.isbn}`, 28 * scale, ph - 22 * scale);
    return off;
  }

  if (pageIndex === null || pageIndex >= book.pages.length) {
    ctx.fillStyle = '#F3EEE4';
    ctx.fillRect(0, 0, pw, ph);
    ctx.fillStyle = '#57534E';
    ctx.font = `italic ${Math.round(20 * scale)}px "Fraunces", Georgia, serif`;
    ctx.textAlign = 'center';
    ctx.fillText('Akhir Edisi Digital', pw / 2, ph * 0.46);
    ctx.font = `400 ${Math.round(12 * scale)}px "JetBrains Mono", monospace`;
    ctx.fillText(`Pustaka Literasi · ISBN ${book.isbn}`, pw / 2, ph * 0.53);
    ctx.textAlign = 'left';
    return off;
  }

  const pageText = book.pages[pageIndex] || '';
  const padX = 30 * scale;

  if (isLeftPage) {
    const splitY = ph * 0.47;
    drawCoverArtwork(
      ctx,
      coverImg,
      book.accentColor,
      16 * scale,
      16 * scale,
      pw - 32 * scale,
      ph * 0.43,
      book.genre,
    );

    ctx.fillStyle = '#E8DFCF';
    ctx.fillRect(16 * scale, splitY + 8 * scale, pw - 32 * scale, ph - splitY - 24 * scale);

    ctx.fillStyle = '#292524';
    ctx.font = `400 ${Math.round(14.5 * scale)}px Georgia, serif`;
    const words = pageText.split(/\s+/);
    let cy = splitY + 42 * scale;
    let line = '';
    const maxW = pw - padX * 2 - 12 * scale;
    for (const word of words) {
      const test = line ? `${line} ${word}` : word;
      if (ctx.measureText(test).width > maxW) {
        ctx.fillText(line, padX + 4 * scale, cy);
        line = word;
        cy += 24 * scale;
      } else {
        line = test;
      }
    }
    if (line) ctx.fillText(line, padX + 4 * scale, cy);

    ctx.fillStyle = '#57534E';
    ctx.font = `italic 600 ${Math.round(13 * scale)}px "Fraunces", Georgia, serif`;
    ctx.fillText(book.author, padX + 4 * scale, ph - 42 * scale);

    ctx.fillStyle = '#78716C';
    ctx.font = `500 ${Math.round(11 * scale)}px "JetBrains Mono", monospace`;
    ctx.fillText(`Halaman ${pageIndex + 2}`, padX + 4 * scale, ph - 22 * scale);
  } else {
    const headlineY = 70 * scale;
    ctx.fillStyle = '#B5924C';
    ctx.font = `italic 600 ${Math.round(30 * scale)}px "Fraunces", Georgia, serif`;
    const chapterHeading = pageIndex === 1 ? book.genre.toLowerCase() : `bagian ${pageIndex + 1}`;
    ctx.fillText(chapterHeading, padX, headlineY);

    const insetW = Math.min(180 * scale, pw * 0.44);
    const insetH = 220 * scale;
    const insetX = padX;
    const insetY = headlineY + 30 * scale;

    ctx.save();
    ctx.translate(insetX + insetW / 2, insetY + insetH / 2);
    ctx.rotate(-0.045);
    ctx.shadowColor = 'rgba(0,0,0,0.16)';
    ctx.shadowBlur = 14 * scale;
    ctx.shadowOffsetY = 5 * scale;
    ctx.fillStyle = '#FFFFFF';
    ctx.fillRect(-insetW / 2 - 5 * scale, -insetH / 2 - 5 * scale, insetW + 10 * scale, insetH + 10 * scale);
    ctx.shadowColor = 'transparent';
    drawCoverArtwork(
      ctx,
      coverImg,
      book.accentColor,
      -insetW / 2,
      -insetH / 2,
      insetW,
      insetH,
      book.genre,
    );
    ctx.restore();

    const colX = insetX + insetW + 22 * scale;
    const colW = Math.max(96 * scale, pw - padX - colX);
    ctx.fillStyle = '#292524';
    ctx.font = `400 ${Math.round(14 * scale)}px Georgia, serif`;
    const words = pageText.split(/\s+/);
    let cy = insetY + 20 * scale;
    let line = '';

    for (const word of words) {
      const activeWidth = cy < insetY + insetH + 18 * scale ? colW : pw - padX * 2;
      const activeX = cy < insetY + insetH + 18 * scale ? colX : padX;
      const test = line ? `${line} ${word}` : word;
      if (ctx.measureText(test).width > activeWidth) {
        ctx.fillText(line, activeX, cy);
        line = word;
        cy += 23 * scale;
      } else {
        line = test;
      }
    }
    if (line) {
      const finalX = cy < insetY + insetH + 18 * scale ? colX : padX;
      ctx.fillText(line, finalX, cy);
    }

    ctx.fillStyle = '#78716C';
    ctx.font = `400 ${Math.round(10.5 * scale)}px "Plus Jakarta Sans", sans-serif`;
    ctx.fillText(`${book.title} · ${book.publishedYear}`, padX, ph - 24 * scale);
    ctx.textAlign = 'right';
    ctx.font = `500 ${Math.round(11 * scale)}px "JetBrains Mono", monospace`;
    ctx.fillText(`${pageIndex + 2}`, pw - padX, ph - 24 * scale);
    ctx.textAlign = 'left';
  }

  // Subtle baked-in spine crease shading on inner binding edge so turning sheets lift cleanly
  const creaseW = Math.max(14, Math.round(24 * scale));
  if (isLeftPage) {
    const g = ctx.createLinearGradient(pw - creaseW, 0, pw, 0);
    g.addColorStop(0, 'rgba(0,0,0,0)');
    g.addColorStop(0.65, 'rgba(0,0,0,0.05)');
    g.addColorStop(1, 'rgba(0,0,0,0.16)');
    ctx.fillStyle = g;
    ctx.fillRect(pw - creaseW, 0, creaseW, ph);
  } else {
    const g = ctx.createLinearGradient(0, 0, creaseW, 0);
    g.addColorStop(0, 'rgba(0,0,0,0.16)');
    g.addColorStop(0.35, 'rgba(0,0,0,0.05)');
    g.addColorStop(1, 'rgba(0,0,0,0)');
    ctx.fillStyle = g;
    ctx.fillRect(0, 0, creaseW, ph);
  }

  return off;
}

function tracePolygon(ctx: CanvasRenderingContext2D, pts: Point2D[]) {
  if (pts.length === 0) return;
  ctx.beginPath();
  ctx.moveTo(pts[0].x, pts[0].y);
  for (let i = 1; i < pts.length; i++) {
    ctx.lineTo(pts[i].x, pts[i].y);
  }
  ctx.closePath();
}

/**
 * Renders a crisp 60fps Turn.js / Flipsnack-style diagonal corner-peel page turn
 * relative to origin (0, 0) = spine top.
 */
function drawCornerPeelSheet(
  ctx: CanvasRenderingContext2D,
  pageW: number,
  pageH: number,
  direction: 'next' | 'prev',
  progress: number,
  corner: 'bottom' | 'top',
  frontOffscreen: HTMLCanvasElement,
  underOffscreen: HTMLCanvasElement | null,
  backOffscreen: HTMLCanvasElement | null,
  customTip?: Point2D | null,
  underStageFill?: string,
) {
  const geom = computeCornerPeelGeometry(pageW, pageH, progress, direction, corner, customTip);
  const { normal, foldDist, midpoint, frontPoly, peeledPoly, backPoly, maxBackDepth } = geom;

  // 1. Draw flat un-peeled front area (n·p <= foldDist)
  if (frontPoly.length >= 3) {
    ctx.save();
    tracePolygon(ctx, frontPoly);
    ctx.clip();
    const frontX = direction === 'next' ? 0 : -pageW;
    ctx.drawImage(frontOffscreen, frontX, 0, pageW, pageH);
    ctx.restore();
  }

  // 2. Draw revealed underlying page in the peeled corner region (n·p >= foldDist)
  if (peeledPoly.length >= 3) {
    ctx.save();
    tracePolygon(ctx, peeledPoly);
    ctx.clip();

    const underX = direction === 'next' ? 0 : -pageW;
    if (underOffscreen) {
      ctx.drawImage(underOffscreen, underX, 0, pageW, pageH);
    } else if (underStageFill && underStageFill !== 'transparent') {
      ctx.fillStyle = underStageFill;
      ctx.fillRect(underX - 4, -4, pageW + 8, pageH + 8);
    } else if (!underStageFill) {
      ctx.fillStyle = '#F5F2EC';
      ctx.fillRect(underX, 0, pageW, pageH);
    }

    // Diagonal cast shadow falling onto revealed page along the fold crease
    if (underOffscreen || !underStageFill) {
      const shadowSpan = Math.min(48, Math.max(18, pageW * 0.11));
      const grad = ctx.createLinearGradient(
        midpoint.x,
        midpoint.y,
        midpoint.x + normal.x * shadowSpan,
        midpoint.y + normal.y * shadowSpan,
      );
      grad.addColorStop(0, 'rgba(0, 0, 0, 0.24)');
      grad.addColorStop(0.45, 'rgba(0, 0, 0, 0.08)');
      grad.addColorStop(1, 'rgba(0, 0, 0, 0)');
      ctx.fillStyle = grad;
      ctx.fillRect(underX - 4, -4, pageW + 8, pageH + 8);
    }
    ctx.restore();
  }

  // 3. Draw lifted diagonal curled sheet flap (reflected polygon)
  if (backPoly.length >= 3) {
    // 3a. Soft drop shadow underneath the lifted curled corner
    ctx.save();
    ctx.shadowColor = 'rgba(0, 0, 0, 0.28)';
    ctx.shadowBlur = 22;
    ctx.shadowOffsetX = direction === 'next' ? -5 : 5;
    ctx.shadowOffsetY = 5;
    ctx.fillStyle = '#FCFBF8';
    tracePolygon(ctx, backPoly);
    ctx.fill();
    ctx.restore();

    // 3b. Reflected back-side content + 3D cylindrical curl highlight
    ctx.save();
    tracePolygon(ctx, backPoly);
    ctx.clip();

    ctx.fillStyle = '#FCFBF8';
    tracePolygon(ctx, backPoly);
    ctx.fill();

    if (backOffscreen) {
      ctx.save();
      const nx = normal.x;
      const ny = normal.y;
      ctx.transform(
        1 - 2 * nx * nx,
        -2 * nx * ny,
        -2 * nx * ny,
        1 - 2 * ny * ny,
        2 * foldDist * nx,
        2 * foldDist * ny,
      );
      if (direction === 'next') {
        ctx.translate(pageW, 0);
        ctx.scale(-1, 1);
      } else {
        ctx.scale(-1, 1);
      }
      ctx.drawImage(backOffscreen, 0, 0, pageW, pageH);
      ctx.restore();
    }

    // Cylindrical specular paper roll gradient perpendicular to fold line (-normal direction)
    const curlDepth = Math.max(12, maxBackDepth);
    const curlGrad = ctx.createLinearGradient(
      midpoint.x,
      midpoint.y,
      midpoint.x - normal.x * curlDepth,
      midpoint.y - normal.y * curlDepth,
    );
    curlGrad.addColorStop(0, 'rgba(0, 0, 0, 0.16)');
    curlGrad.addColorStop(0.08, 'rgba(255, 255, 255, 0.44)');
    curlGrad.addColorStop(0.28, 'rgba(255, 255, 255, 0.06)');
    curlGrad.addColorStop(0.75, 'rgba(0, 0, 0, 0.04)');
    curlGrad.addColorStop(1, 'rgba(0, 0, 0, 0.14)');
    ctx.fillStyle = curlGrad;
    tracePolygon(ctx, backPoly);
    ctx.fill();

    // Crisp outer paper edge definition
    ctx.strokeStyle = 'rgba(0, 0, 0, 0.09)';
    ctx.lineWidth = 1;
    tracePolygon(ctx, backPoly);
    ctx.stroke();

    ctx.restore();
  }
}

export function ReaderView({
  book: initialBook = null,
  bookId = null,
  isEmbed = false,
  onClose,
}: ReaderViewProps) {
  const [fetchedBook, setFetchedBook] = useState<DigitalBook | null>(null);
  const [bookFetching, setBookFetching] = useState(false);
  const [bookFetchError, setBookFetchError] = useState<string | null>(null);

  const book =
    initialBook && (!bookId || initialBook.id === bookId)
      ? initialBook
      : fetchedBook && (!bookId || fetchedBook.id === bookId)
        ? fetchedBook
        : null;

  useEffect(() => {
    if (!bookId || (initialBook && initialBook.id === bookId)) {
      setBookFetchError(null);
      setBookFetching(false);
      return;
    }
    let cancelled = false;
    setBookFetching(true);
    setBookFetchError(null);
    fetch(`/api/books/digital/${encodeURIComponent(bookId)}`)
      .then(async (res) => {
        if (!res.ok) throw new Error('Buku digital tidak ditemukan.');
        return (await res.json()) as DigitalBook;
      })
      .then((loaded) => {
        if (!cancelled) {
          setFetchedBook(loaded);
          setBookFetching(false);
        }
      })
      .catch((err) => {
        if (!cancelled) {
          setBookFetchError(
            err instanceof Error ? err.message : 'Gagal memuat dokumen digital.',
          );
          setBookFetching(false);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [bookId, initialBook]);

  // Kunci overflow pada body saat mode baca aktif agar tidak ada scrollbar mengganggu
  useEffect(() => {
    if (!book && !bookId) return;
    document.body.classList.add('overflow-hidden');
    return () => {
      document.body.classList.remove('overflow-hidden');
    };
  }, [book, bookId]);

  const stageRef = useRef<HTMLDivElement | null>(null);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const coverImgRef = useRef<HTMLImageElement | null>(null);
  const pageCacheRef = useRef<Map<string, HTMLCanvasElement>>(new Map());
  const pdfDocRef = useRef<PDFDocumentProxy | null>(null);
  const pdfPendingRef = useRef<Set<string>>(new Set());
  const activeBookIdRef = useRef<string | null>(null);
  const stepIdxRef = useRef(1);
  const rafRef = useRef<number | null>(null);
  const isAnimatingRef = useRef(false);
  const idleTimerRef = useRef<number | null>(null);
  const hoverBarRef = useRef(false);
  const hoverPeelingRef = useRef(false);
  const dragStateRef = useRef<{
    active: boolean;
    startX: number;
    direction: 'next' | 'prev';
    corner: 'bottom' | 'top';
    fromStep: number;
    toStep: number;
    progress: number;
    customTip: Point2D | null;
    moved: boolean;
  } | null>(null);

  const ttsPauseTimerRef = useRef<number | null>(null);
  const ttsSessionIdRef = useRef(0);

  const [stepIdx, setStepIdx] = useState(1);
  const [zoom, setZoom] = useState(1);
  const [isBusy, setIsBusy] = useState(false);
  const [showThumbnails, setShowThumbnails] = useState(false);
  const [showTtsSettings, setShowTtsSettings] = useState(false);
  const [showSttPanel, setShowSttPanel] = useState(false);
  const [sttReferenceText, setSttReferenceText] = useState('');
  const [controlsVisible, setControlsVisible] = useState(true);
  const [isSpeaking, setIsSpeaking] = useState(false);
  const [ttsLabel, setTtsLabel] = useState('TTS');
  const [ttsError, setTtsError] = useState<string | null>(null);
  const [ttsRate, setTtsRate] = useState(1.0);
  const [ttsPitch, setTtsPitch] = useState(1.0);
  const [ttsVolume, setTtsVolume] = useState(1.0);
  const [pdfNumPages, setPdfNumPages] = useState<number | null>(null);
  const [pdfLoading, setPdfLoading] = useState(false);
  const [viewport, setViewport] = useState({ width: 1440, height: 900 });

  stepIdxRef.current = stepIdx;

  const stopAllTtsPlayback = useCallback(() => {
    ttsSessionIdRef.current += 1;
    if (ttsPauseTimerRef.current !== null) {
      window.clearTimeout(ttsPauseTimerRef.current);
      ttsPauseTimerRef.current = null;
    }
    if (typeof window !== 'undefined' && 'speechSynthesis' in window) {
      window.speechSynthesis.cancel();
    }
    setIsSpeaking(false);
    setTtsLabel('TTS');
  }, []);

  const { isMobile, pageW, pageH, pageTopMargin, canvasW, canvasH } =
    computeFluidReaderLayout(viewport.width, viewport.height, zoom);

  const renderFrameRef = useRef<
    ((activeBook: DigitalBook, currentStep: number, turn: ActiveTurn | null) => void) | null
  >(null);

  const schedulePdfPageRender = useCallback(
    (
      activeBook: DigitalBook,
      pdfPageNumber: number,
      isLeftPage: boolean,
      pw: number,
      ph: number,
      cacheKey: string,
    ) => {
      const doc = pdfDocRef.current;
      if (!doc || pdfPageNumber < 1 || pdfPageNumber > doc.numPages) return;
      if (pdfPendingRef.current.has(cacheKey)) return;

      pdfPendingRef.current.add(cacheKey);
      const dpr = Math.min(window.devicePixelRatio || 1, 2);

      void (async () => {
        try {
          const pdfPage = await doc.getPage(pdfPageNumber);
          if (activeBookIdRef.current !== activeBook.id || pdfDocRef.current !== doc) return;

          const baseVp = pdfPage.getViewport({ scale: 1 });
          const targetW = Math.round(pw * dpr);
          const targetH = Math.round(ph * dpr);
          const fitScale = Math.min(targetW / baseVp.width, targetH / baseVp.height);
          const scaledVp = pdfPage.getViewport({ scale: fitScale });

          const pageCanvas = document.createElement('canvas');
          pageCanvas.width = Math.max(1, Math.round(scaledVp.width));
          pageCanvas.height = Math.max(1, Math.round(scaledVp.height));

          await pdfPage.render({ canvas: pageCanvas, viewport: scaledVp }).promise;
          if (activeBookIdRef.current !== activeBook.id || pdfDocRef.current !== doc) return;

          const off = document.createElement('canvas');
          off.width = targetW;
          off.height = targetH;
          const octx = off.getContext('2d');
          if (octx) {
            octx.fillStyle = '#FFFFFF';
            octx.fillRect(0, 0, targetW, targetH);
            const dx = Math.round((targetW - pageCanvas.width) / 2);
            const dy = Math.round((targetH - pageCanvas.height) / 2);
            octx.drawImage(pageCanvas, dx, dy);

            // Subtle inner spine crease shading
            const creaseW = Math.max(14, Math.round(22 * dpr));
            if (isLeftPage) {
              const g = octx.createLinearGradient(targetW - creaseW, 0, targetW, 0);
              g.addColorStop(0, 'rgba(0,0,0,0)');
              g.addColorStop(1, 'rgba(0,0,0,0.14)');
              octx.fillStyle = g;
              octx.fillRect(targetW - creaseW, 0, creaseW, targetH);
            } else {
              const g = octx.createLinearGradient(0, 0, creaseW, 0);
              g.addColorStop(0, 'rgba(0,0,0,0.14)');
              g.addColorStop(1, 'rgba(0,0,0,0)');
              octx.fillStyle = g;
              octx.fillRect(0, 0, creaseW, targetH);
            }
          }

          // Bound LRU page cache for low-RAM (2GB) devices
          if (pageCacheRef.current.size > 12) {
            const oldestKey = pageCacheRef.current.keys().next().value;
            if (oldestKey) pageCacheRef.current.delete(oldestKey);
          }
          pageCacheRef.current.set(cacheKey, off);

          if (!isAnimatingRef.current && renderFrameRef.current) {
            renderFrameRef.current(activeBook, stepIdxRef.current, null);
          }
        } catch {
          // Keep placeholder fallback cleanly if a single PDF page fails to decode
        } finally {
          pdfPendingRef.current.delete(cacheKey);
        }
      })();
    },
    [],
  );

  const getCachedPage = useCallback(
    (
      activeBook: DigitalBook,
      pageIndex: number | null,
      isCover: boolean,
      isLeftPage: boolean,
      pw: number,
      ph: number,
    ): HTMLCanvasElement => {
      const pdfDoc = pdfDocRef.current;
      const pdfPageNumber = isCover ? 1 : pageIndex !== null ? pageIndex + 2 : null;
      const useRealPdf =
        Boolean(pdfDoc) &&
        pdfPageNumber !== null &&
        pdfPageNumber >= 1 &&
        pdfPageNumber <= (pdfDoc?.numPages || 0);

      const key = `${activeBook.id}:${useRealPdf ? `pdf-${pdfPageNumber}` : isCover ? 'cover' : pageIndex ?? 'end'}:${isLeftPage ? 'L' : 'R'}:${pw}x${ph}`;
      const existing = pageCacheRef.current.get(key);
      if (existing) return existing;

      if (useRealPdf && pdfPageNumber !== null) {
        schedulePdfPageRender(activeBook, pdfPageNumber, isLeftPage, pw, ph, key);
      }

      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      const fallbackBook =
        useRealPdf && pdfPageNumber !== null && !isCover
          ? {
              ...activeBook,
              pages: activeBook.pages.length >= (pageIndex ?? 0) + 1
                ? activeBook.pages
                : Object.assign([], activeBook.pages, {
                    [pageIndex ?? 0]: `Memuat halaman ${pdfPageNumber} dari dokumen PDF "${activeBook.title}"...`,
                  }),
            }
          : activeBook;

      const created = createCachedPageCanvas(
        fallbackBook,
        coverImgRef.current,
        pageIndex,
        isCover,
        isLeftPage,
        pw,
        ph,
        dpr,
      );
      if (!useRealPdf) {
        pageCacheRef.current.set(key, created);
      }
      return created;
    },
    [schedulePdfPageRender],
  );

  const renderFrame = useCallback(
    (activeBook: DigitalBook, currentStep: number, turn: ActiveTurn | null) => {
      const canvas = canvasRef.current;
      if (!canvas) return;
      const ctx = canvas.getContext('2d');
      if (!ctx) return;

      // Transparent canvas stage so the warm wooden desk texture shows directly under the book
      ctx.clearRect(0, 0, canvasW, canvasH);

      const pageTop = pageTopMargin;

      const effectiveContentCount = pdfNumPages ? Math.max(0, pdfNumPages - 1) : activeBook.pages.length;

      if (isMobile) {
        // Responsive Single-Page Mobile Flipbook with Diagonal Corner Peel
        const totalMobilePages = 1 + effectiveContentCount;
        const clampedStep = Math.min(Math.max(0, currentStep), totalMobilePages - 1);
        const leftX = (canvasW - pageW) / 2;

        ctx.save();
        ctx.shadowColor = 'rgba(0,0,0,0.45)';
        ctx.shadowBlur = 20;
        ctx.shadowOffsetY = 8;
        ctx.fillStyle = '#FFFFFF';
        ctx.fillRect(leftX, pageTop, pageW, pageH);
        ctx.restore();

        if (!turn) {
          const off = getCachedPage(
            activeBook,
            clampedStep === 0 ? null : clampedStep - 1,
            clampedStep === 0,
            clampedStep % 2 === 1,
            pageW,
            pageH,
          );
          ctx.drawImage(off, leftX, pageTop, pageW, pageH);
        } else {
          const fromOff = getCachedPage(
            activeBook,
            turn.fromStep === 0 ? null : turn.fromStep - 1,
            turn.fromStep === 0,
            turn.fromStep % 2 === 1,
            pageW,
            pageH,
          );
          const toOff = getCachedPage(
            activeBook,
            turn.toStep === 0 ? null : turn.toStep - 1,
            turn.toStep === 0,
            turn.toStep % 2 === 1,
            pageW,
            pageH,
          );
          ctx.save();
          ctx.translate(leftX, pageTop);
          if (turn.direction === 'next') {
            drawCornerPeelSheet(
              ctx,
              pageW,
              pageH,
              'next',
              turn.progress,
              turn.corner,
              fromOff,
              toOff,
              null,
              turn.customTip,
            );
          } else {
            // Reversing corner peel reveals previous page smoothly from left edge
            drawCornerPeelSheet(
              ctx,
              pageW,
              pageH,
              'next',
              1 - turn.progress,
              turn.corner,
              toOff,
              fromOff,
              null,
              turn.customTip,
            );
          }
          ctx.restore();
        }
        return;
      }

      // Desktop / Tablet Full 2-Page Spread Mode
      const leftX = 24;
      const spineX = leftX + pageW;
      const rightX = spineX;
      const currentSpread = getMagazineBookSpread(Math.max(1, effectiveContentCount), currentStep);
      const tabs = getBookIndexTabs(currentSpread.totalSpreads);

      ctx.save();
      ctx.shadowColor = 'rgba(0, 0, 0, 0.48)';
      ctx.shadowBlur = 28;
      ctx.shadowOffsetY = 10;
      ctx.fillStyle = '#FFFFFF';
      if (!turn && currentSpread.isCover) {
        ctx.fillRect(rightX, pageTop, pageW, pageH);
      } else if (turn) {
        const from = getMagazineBookSpread(Math.max(1, effectiveContentCount), turn.fromStep);
        const to = getMagazineBookSpread(Math.max(1, effectiveContentCount), turn.toStep);
        if (from.isCover && turn.direction === 'next') {
          ctx.fillRect(rightX, pageTop, pageW, pageH);
        } else if (to.isCover && turn.direction === 'prev') {
          ctx.fillRect(rightX, pageTop, pageW, pageH);
        } else {
          ctx.fillRect(leftX, pageTop, pageW * 2, pageH);
        }
      } else {
        ctx.fillRect(leftX, pageTop, pageW * 2, pageH);
      }
      ctx.restore();

      // Pastel right-edge physical tabs
      if (!currentSpread.isCover || turn) {
        tabs.forEach((tab, idx) => {
          const tabW = 26;
          const tabH = Math.min(74, Math.floor(pageH * 0.14));
          const tabX = rightX + pageW - 2;
          const tabY = pageTop + 26 + idx * (tabH + 8);
          ctx.save();
          ctx.fillStyle = tab.color;
          ctx.beginPath();
          ctx.roundRect(tabX, tabY, tabW, tabH, [0, 6, 6, 0]);
          ctx.fill();

          ctx.translate(tabX + tabW / 2, tabY + tabH / 2);
          ctx.rotate(Math.PI / 2);
          ctx.fillStyle = '#44403C';
          ctx.font = '600 10px "Plus Jakarta Sans", sans-serif';
          ctx.textAlign = 'center';
          ctx.textBaseline = 'middle';
          ctx.fillText(tab.label, 0, 0);
          ctx.restore();
        });
      }

      if (!turn) {
        if (currentSpread.isCover) {
          const coverOff = getCachedPage(activeBook, null, true, false, pageW, pageH);
          ctx.drawImage(coverOff, rightX, pageTop, pageW, pageH);
        } else {
          const leftOff = getCachedPage(
            activeBook,
            currentSpread.leftPageIndex,
            false,
            true,
            pageW,
            pageH,
          );
          const rightOff = getCachedPage(
            activeBook,
            currentSpread.rightPageIndex,
            false,
            false,
            pageW,
            pageH,
          );
          ctx.drawImage(leftOff, leftX, pageTop, pageW, pageH);
          ctx.drawImage(rightOff, rightX, pageTop, pageW, pageH);
        }
      } else {
        const from = getMagazineBookSpread(Math.max(1, effectiveContentCount), turn.fromStep);
        const to = getMagazineBookSpread(Math.max(1, effectiveContentCount), turn.toStep);

        if (turn.direction === 'next') {
          if (!from.isCover) {
            const leftBase = getCachedPage(activeBook, from.leftPageIndex, false, true, pageW, pageH);
            ctx.drawImage(leftBase, leftX, pageTop, pageW, pageH);
          }
          const frontOff = getCachedPage(
            activeBook,
            from.rightPageIndex,
            from.isCover,
            false,
            pageW,
            pageH,
          );
          const underOff = getCachedPage(
            activeBook,
            to.rightPageIndex,
            to.isCover,
            false,
            pageW,
            pageH,
          );
          const backOff = getCachedPage(
            activeBook,
            to.leftPageIndex,
            false,
            true,
            pageW,
            pageH,
          );

          ctx.save();
          ctx.translate(spineX, pageTop);
          drawCornerPeelSheet(
            ctx,
            pageW,
            pageH,
            'next',
            turn.progress,
            turn.corner,
            frontOff,
            underOff,
            backOff,
            turn.customTip,
          );
          ctx.restore();
        } else {
          const frontOff = getCachedPage(
            activeBook,
            from.leftPageIndex,
            false,
            true,
            pageW,
            pageH,
          );
          const underOff = to.isCover
            ? null
            : getCachedPage(activeBook, to.leftPageIndex, false, true, pageW, pageH);
          const rightBase = getCachedPage(
            activeBook,
            from.rightPageIndex,
            from.isCover,
            false,
            pageW,
            pageH,
          );
          ctx.drawImage(rightBase, rightX, pageTop, pageW, pageH);

          const backOff = getCachedPage(
            activeBook,
            to.rightPageIndex,
            to.isCover,
            false,
            pageW,
            pageH,
          );

          ctx.save();
          ctx.translate(spineX, pageTop);
          drawCornerPeelSheet(
            ctx,
            pageW,
            pageH,
            'prev',
            turn.progress,
            turn.corner,
            frontOff,
            underOff,
            backOff,
            turn.customTip,
            to.isCover ? 'transparent' : undefined,
          );
          ctx.restore();
        }
      }

      if (!turn && !currentSpread.isCover) {
        const gutter = ctx.createLinearGradient(spineX - 24, 0, spineX + 24, 0);
        gutter.addColorStop(0, 'rgba(0,0,0,0)');
        gutter.addColorStop(0.5, 'rgba(0,0,0,0.12)');
        gutter.addColorStop(1, 'rgba(0,0,0,0)');
        ctx.fillStyle = gutter;
        ctx.fillRect(spineX - 24, pageTop, 48, pageH);
      }
    },
    [canvasW, canvasH, pageW, pageH, pageTopMargin, isMobile, pdfNumPages, getCachedPage],
  );

  renderFrameRef.current = renderFrame;

  // Track fullscreen container resize smoothly (RWD)
  useEffect(() => {
    if (!book) return;
    const updateSize = () => {
      if (stageRef.current) {
        setViewport({
          width: stageRef.current.clientWidth || window.innerWidth,
          height: stageRef.current.clientHeight || window.innerHeight,
        });
      } else {
        setViewport({ width: window.innerWidth, height: window.innerHeight });
      }
    };
    updateSize();
    const ro = new ResizeObserver(updateSize);
    if (stageRef.current) ro.observe(stageRef.current);
    window.addEventListener('resize', updateSize);
    return () => {
      ro.disconnect();
      window.removeEventListener('resize', updateSize);
    };
  }, [book]);

  // Configure main canvas buffer only when logical dimensions change
  useEffect(() => {
    if (!book || !canvasRef.current) return;
    const canvas = canvasRef.current;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    canvas.width = Math.round(canvasW * dpr);
    canvas.height = Math.round(canvasH * dpr);
    canvas.style.width = '';
    canvas.style.height = '';
    canvas.style.maxWidth = '';
    canvas.style.maxHeight = '';
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

    if (!isAnimatingRef.current && renderFrameRef.current) {
      renderFrameRef.current(book, stepIdxRef.current, null);
    }
  }, [book, canvasW, canvasH]);

  // Redraw active spread cleanly when stepIdx or renderFrame changes (without clearing canvas sizing)
  useEffect(() => {
    if (!book || !canvasRef.current || isAnimatingRef.current) return;
    renderFrame(book, stepIdx, null);
  }, [book, stepIdx, renderFrame]);

  // Mousehover bottom bar auto-reveal & idle fade
  const nudgeControlsVisible = useCallback(() => {
    setControlsVisible(true);
    if (idleTimerRef.current) window.clearTimeout(idleTimerRef.current);
    idleTimerRef.current = window.setTimeout(() => {
      if (!hoverBarRef.current && !showThumbnails && !showTtsSettings && !showSttPanel) {
        setControlsVisible(false);
      }
    }, 2600);
  }, [showThumbnails, showTtsSettings, showSttPanel]);

  const nudgeControlsRef = useRef(nudgeControlsVisible);
  nudgeControlsRef.current = nudgeControlsVisible;

  // Reset state, preload cover & PDF document only when the selected book changes
  useEffect(() => {
    if (rafRef.current) cancelAnimationFrame(rafRef.current);
    isAnimatingRef.current = false;
    pageCacheRef.current.clear();
    pdfPendingRef.current.clear();
    setZoom(1);
    setShowThumbnails(false);
    setControlsVisible(true);
    setTtsError(null);
    stopAllTtsPlayback();
    setPdfNumPages(null);
    setPdfLoading(false);

    if (pdfDocRef.current) {
      void pdfDocRef.current.loadingTask.destroy();
      pdfDocRef.current = null;
    }

    if (!book) {
      activeBookIdRef.current = null;
      coverImgRef.current = null;
      setIsBusy(false);
      return;
    }

    const activeBook = book;
    activeBookIdRef.current = activeBook.id;
    let disposed = false;
    const startStep = 1;
    setStepIdx(startStep);
    stepIdxRef.current = startStep;

    const runOpenAnim = () => {
      isAnimatingRef.current = true;
      setIsBusy(true);
      const duration = 560;
      const t0 = performance.now();
      const tick = (now: number) => {
        if (disposed) return;
        const p = Math.min(1, (now - t0) / duration);
        renderFrameRef.current?.(activeBook, 0, {
          fromStep: 0,
          toStep: startStep,
          direction: 'next',
          progress: p,
          corner: 'bottom',
        });
        if (p < 1) {
          rafRef.current = requestAnimationFrame(tick);
        } else {
          isAnimatingRef.current = false;
          setIsBusy(false);
          renderFrameRef.current?.(activeBook, stepIdxRef.current, null);
        }
      };
      rafRef.current = requestAnimationFrame(tick);
    };

    if (activeBook.coverUrl) {
      const img = new Image();
      img.onload = () => {
        if (disposed) return;
        coverImgRef.current = img;
        if (!pdfDocRef.current) {
          pageCacheRef.current.clear();
          if (!isAnimatingRef.current) {
            renderFrameRef.current?.(activeBook, stepIdxRef.current, null);
          }
        }
      };
      img.src = activeBook.coverUrl;
    } else {
      coverImgRef.current = null;
    }

    let activeLoadingTask: ReturnType<typeof pdfjsLib.getDocument> | null = null;
    if (activeBook.pdfUrl) {
      setPdfLoading(true);
      activeLoadingTask = pdfjsLib.getDocument({
        url: `/api/books/digital/${encodeURIComponent(activeBook.id)}/pdf`,
        disableAutoFetch: true,
        disableStream: false,
      });
      activeLoadingTask.promise
        .then((doc) => {
          if (disposed || activeBookIdRef.current !== activeBook.id) {
            void activeLoadingTask?.destroy();
            return;
          }
          pdfDocRef.current = doc;
          pageCacheRef.current.clear();
          pdfPendingRef.current.clear();
          setPdfNumPages(doc.numPages);
          setPdfLoading(false);
          if (doc.numPages <= 1) {
            setStepIdx(0);
            stepIdxRef.current = 0;
          }
          if (!isAnimatingRef.current) {
            renderFrameRef.current?.(activeBook, doc.numPages <= 1 ? 0 : stepIdxRef.current, null);
          }
        })
        .catch(() => {
          if (!disposed) setPdfLoading(false);
        });
    }

    runOpenAnim();
    nudgeControlsRef.current();

    return () => {
      disposed = true;
      if (rafRef.current) cancelAnimationFrame(rafRef.current);
      if (idleTimerRef.current) window.clearTimeout(idleTimerRef.current);
      stopAllTtsPlayback();
      if (pdfDocRef.current) {
        void pdfDocRef.current.loadingTask.destroy();
        pdfDocRef.current = null;
      } else if (activeLoadingTask) {
        void activeLoadingTask.destroy();
      }
      pageCacheRef.current.clear();
      pdfPendingRef.current.clear();
      isAnimatingRef.current = false;
    };
  }, [book, stopAllTtsPlayback]);

  const effectiveContentPagesCount = book
    ? pdfNumPages
      ? Math.max(1, pdfNumPages - 1)
      : book.pages.length
    : 1;

  const totalSteps = book
    ? isMobile
      ? pdfNumPages ?? 1 + book.pages.length
      : pdfNumPages === 1
        ? 1
        : getMagazineBookSpread(effectiveContentPagesCount, 0).totalSpreads
    : 1;

  const flipToStep = useCallback(
    (targetStep: number, initialProgress = 0, corner: 'bottom' | 'top' = 'bottom') => {
      if (!book || isAnimatingRef.current) return;
      const clamped = Math.min(Math.max(0, targetStep), totalSteps - 1);
      if (clamped === stepIdx && initialProgress === 0) return;

      setTtsError(null);
      stopAllTtsPlayback();

      const direction: 'next' | 'prev' = clamped >= stepIdx ? 'next' : 'prev';
      const activeBook = book;
      const fromStep = stepIdx;

      isAnimatingRef.current = true;
      setIsBusy(true);
      const duration = Math.max(180, 560 * (1 - initialProgress));
      const startTime = performance.now();

      const step = (now: number) => {
        const elapsedFraction = Math.min(1, (now - startTime) / duration);
        const progress = initialProgress + (1 - initialProgress) * elapsedFraction;
        renderFrame(activeBook, fromStep, {
          fromStep,
          toStep: clamped,
          direction,
          progress,
          corner,
        });
        if (elapsedFraction < 1) {
          rafRef.current = requestAnimationFrame(step);
        } else {
          isAnimatingRef.current = false;
          setStepIdx(clamped);
          setIsBusy(false);
          renderFrame(activeBook, clamped, null);
        }
      };

      rafRef.current = requestAnimationFrame(step);
    },
    [book, stepIdx, totalSteps, renderFrame, stopAllTtsPlayback],
  );

  useEffect(() => {
    if (!book) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'ArrowRight') {
        e.preventDefault();
        nudgeControlsVisible();
        flipToStep(stepIdx + 1);
      } else if (e.key === 'ArrowLeft') {
        e.preventDefault();
        nudgeControlsVisible();
        flipToStep(stepIdx - 1);
      } else if (e.key === 'Escape' && !isEmbed) {
        onClose?.();
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [book, stepIdx, flipToStep, nudgeControlsVisible, onClose, isEmbed]);

  if (!book) {
    if (!bookId) return null;
    return (
      <div
        data-testid={isEmbed ? 'lms-embed-reader' : 'standalone-reader'}
        className="fixed inset-0 z-50 w-[100vw] h-[100dvh] wood-desk-backdrop overflow-hidden flex flex-col items-center justify-center p-6 text-white select-none"
      >
        <div className="bg-stone-950/85 backdrop-blur-md border border-white/15 rounded-2xl p-6 max-w-sm w-full text-center space-y-4 shadow-2xl">
          <p className="text-sm font-medium text-amber-100">
            {bookFetching
              ? 'Memuat dokumen digital...'
              : bookFetchError || 'Dokumen tidak ditemukan.'}
          </p>
          {!isEmbed && onClose && (
            <button
              type="button"
              onClick={onClose}
              className="inline-flex items-center justify-center gap-2 px-4 py-2.5 min-h-[44px] rounded-xl bg-amber-500 hover:bg-amber-400 text-stone-950 text-xs font-semibold cursor-pointer transition-colors"
            >
              <ArrowLeft className="w-4 h-4" />
              <span>Kembali ke Pustaka</span>
            </button>
          )}
        </div>
      </div>
    );
  }

  const spreadInfo = getMagazineBookSpread(effectiveContentPagesCount, stepIdx);
  const indexTabs = getBookIndexTabs(totalSteps);
  const embedUrl = `/embed/${encodeURIComponent(book.id)}`;
  const pdfProxyUrl = book.pdfUrl ? `/api/books/digital/${encodeURIComponent(book.id)}/pdf` : null;
  const totalDisplayPages = pdfNumPages ?? 1 + book.pages.length;
  const mobileLabel = `${Math.min(stepIdx + 1, totalDisplayPages)} / ${totalDisplayPages}`;
  const displayLabel = isMobile
    ? mobileLabel
    : pdfNumPages === 1
      ? '1 / 1'
      : spreadInfo.displayLabel;

  const leftText =
    spreadInfo.leftPageIndex !== null ? book.pages[spreadInfo.leftPageIndex] || '' : '';
  const rightText =
    spreadInfo.rightPageIndex !== null ? book.pages[spreadInfo.rightPageIndex] || '' : '';
  const activeSpeechText = isMobile
    ? stepIdx === 0
      ? `${book.title}. ${book.synopsis}`
      : book.pages[stepIdx - 1] || `${book.title} halaman ${stepIdx + 1}`
    : spreadInfo.isCover
      ? `${book.title}. Oleh ${book.author}. ${book.synopsis}`
      : [leftText, rightText].filter(Boolean).join(' ') || `${book.title}. ${book.synopsis}`;

  function handlePointerDown(e: PointerEvent<HTMLCanvasElement>) {
    if (isAnimatingRef.current) return;
    nudgeControlsVisible();
    const rect = e.currentTarget.getBoundingClientRect();
    const relX = (e.clientX - rect.left) / rect.width;
    const relY = (e.clientY - rect.top) / rect.height;

    if (!isMobile && relX > 0.92) {
      const idx = Math.floor((relY - 0.06) / 0.14);
      if (idx >= 0 && idx < indexTabs.length) {
        flipToStep(indexTabs[idx].targetSpread);
        return;
      }
    }

    const direction: 'next' | 'prev' = relX >= 0.5 ? 'next' : 'prev';
    const corner: 'bottom' | 'top' = relY < 0.4 ? 'top' : 'bottom';
    const toStep = direction === 'next' ? stepIdx + 1 : stepIdx - 1;
    if (toStep < 0 || toStep >= totalSteps) return;

    e.currentTarget.setPointerCapture(e.pointerId);
    dragStateRef.current = {
      active: true,
      startX: e.clientX,
      direction,
      corner,
      fromStep: stepIdx,
      toStep,
      progress: 0,
      customTip: null,
      moved: false,
    };
  }

  function handlePointerMove(e: PointerEvent<HTMLCanvasElement>) {
    nudgeControlsVisible();
    const drag = dragStateRef.current;
    if (!book) return;

    const rect = e.currentTarget.getBoundingClientRect();
    const scaleX = canvasW / rect.width;
    const scaleY = canvasH / rect.height;
    const spineOriginX = isMobile ? (canvasW - pageW) / 2 : 24 + pageW;
    const localX = (e.clientX - rect.left) * scaleX - spineOriginX;
    const localY = (e.clientY - rect.top) * scaleY - pageTopMargin;

    if (!drag || !drag.active) {
      // Subtle dog-ear corner hover curl when pointer hovers near an outer page corner
      if (!isAnimatingRef.current && !isMobile) {
        const nearRightCorner =
          stepIdx + 1 < totalSteps &&
          localX > pageW * 0.78 &&
          localX <= pageW * 1.02 &&
          ((localY > pageH * 0.72 && localY <= pageH) || (localY >= 0 && localY < pageH * 0.25));
        const nearLeftCorner =
          stepIdx > 0 &&
          localX < -pageW * 0.78 &&
          localX >= -pageW * 1.02 &&
          ((localY > pageH * 0.72 && localY <= pageH) || (localY >= 0 && localY < pageH * 0.25));
        if (nearRightCorner || nearLeftCorner) {
          hoverPeelingRef.current = true;
          const hoverDir = nearRightCorner ? 'next' : 'prev';
          const hoverCorner = localY < pageH * 0.35 ? 'top' : 'bottom';
          renderFrame(book, stepIdx, {
            fromStep: stepIdx,
            toStep: hoverDir === 'next' ? stepIdx + 1 : stepIdx - 1,
            direction: hoverDir,
            progress: 0.14,
            corner: hoverCorner,
          });
        } else if (hoverPeelingRef.current) {
          hoverPeelingRef.current = false;
          renderFrame(book, stepIdx, null);
        }
      }
      return;
    }
    hoverPeelingRef.current = false;

    const delta = drag.startX - e.clientX;
    const signedDelta = drag.direction === 'next' ? delta : -delta;
    if (Math.abs(delta) > 6) drag.moved = true;
    if (!drag.moved) return;

    const p = Math.min(0.95, Math.max(0.05, signedDelta / Math.max(140, pageW * 1.4)));
    drag.progress = p;
    drag.customTip = { x: localX, y: localY };
    renderFrame(book, drag.fromStep, {
      fromStep: drag.fromStep,
      toStep: drag.toStep,
      direction: drag.direction,
      progress: p,
      corner: drag.corner,
      customTip: isMobile ? null : drag.customTip,
    });
  }

  function handlePointerUp(e: PointerEvent<HTMLCanvasElement>) {
    const drag = dragStateRef.current;
    dragStateRef.current = null;
    if (!drag || !drag.active || !book) return;
    try {
      e.currentTarget.releasePointerCapture(e.pointerId);
    } catch {
      // Ignore if pointer already released
    }

    const swipeDeltaX = e.clientX - drag.startX;
    if (Math.abs(swipeDeltaX) > 50) {
      const swipeTarget = swipeDeltaX < -50 ? stepIdx + 1 : stepIdx - 1;
      if (swipeTarget >= 0 && swipeTarget < totalSteps) {
        flipToStep(swipeTarget, drag.progress, drag.corner);
        return;
      }
    }

    if (!drag.moved) {
      flipToStep(drag.toStep, 0, drag.corner);
    } else if (drag.progress >= 0.22) {
      flipToStep(drag.toStep, drag.progress, drag.corner);
    } else {
      renderFrame(book, stepIdx, null);
    }
  }

  async function extractActivePageSpeechText(): Promise<string> {
    let speechText = activeSpeechText;
    const doc = pdfDocRef.current;
    if (doc) {
      const targetPages = isMobile
        ? [stepIdx + 1]
        : spreadInfo.isCover
          ? [1]
          : [
              spreadInfo.leftPageIndex !== null ? spreadInfo.leftPageIndex + 2 : null,
              spreadInfo.rightPageIndex !== null ? spreadInfo.rightPageIndex + 2 : null,
            ].filter((p): p is number => p !== null && p >= 1 && p <= doc.numPages);

      try {
        const chunks: string[] = [];
        for (const pNum of targetPages) {
          const p = await doc.getPage(pNum);
          const tc = await p.getTextContent();
          const lines: string[] = [];
          let currentLine = '';
          for (const item of tc.items) {
            if (!('str' in item)) continue;
            const part = item.str;
            if (part) {
              currentLine = currentLine ? `${currentLine} ${part}` : part;
            }
            if ('hasEOL' in item && item.hasEOL && currentLine.trim()) {
              lines.push(currentLine.replace(/\s+/g, ' ').trim());
              currentLine = '';
            }
          }
          if (currentLine.trim()) {
            lines.push(currentLine.replace(/\s+/g, ' ').trim());
          }
          const joined = lines.join('\n').trim();
          if (joined) chunks.push(joined);
        }
        if (chunks.length > 0) {
          speechText = chunks.join('\n\n');
        }
      } catch {
        // Fallback to metadata/page summary text
      }
    }
    return speechText;
  }

  async function handleToggleTts() {
    if (isSpeaking) {
      stopAllTtsPlayback();
      return;
    }

    if (typeof window === 'undefined' || !('speechSynthesis' in window)) {
      setTtsError('Peramban ini tidak mendukung mesin suara bawaan (SpeechSynthesis).');
      return;
    }

    stopAllTtsPlayback();
    setTtsError(null);
    const sessionId = ttsSessionIdRef.current;

    const speechText = await extractActivePageSpeechText();
    if (ttsSessionIdRef.current !== sessionId) return;

    const chunks = splitTextForNaturalSpeech(speechText);
    if (chunks.length === 0) {
      setTtsError('Tidak ada teks pada halaman ini untuk dibacakan.');
      return;
    }

    const detectedLang = detectLanguageFromText(speechText, book?.language);
    const targetLocale = detectedLang === 'en' ? 'en-US' : 'id-ID';
    const langPrefix = detectedLang === 'en' ? 'en' : 'id';

    const voices = window.speechSynthesis.getVoices();
    const matchedVoice =
      voices.find((v) => v.lang.toLowerCase() === targetLocale.toLowerCase()) ||
      voices.find((v) => v.lang.toLowerCase().startsWith(langPrefix));

    setIsSpeaking(true);
    setTtsLabel(`Stop (${detectedLang.toUpperCase()})`);

    const speakChunkAt = (index: number) => {
      if (ttsSessionIdRef.current !== sessionId) return;
      if (index >= chunks.length) {
        setIsSpeaking(false);
        setTtsLabel('TTS');
        return;
      }

      const chunk = chunks[index];
      const utterance = new SpeechSynthesisUtterance(chunk.text);
      utterance.lang = targetLocale;
      utterance.rate = ttsRate;
      utterance.pitch = ttsPitch;
      utterance.volume = ttsVolume;
      if (matchedVoice) {
        utterance.voice = matchedVoice;
      }

      utterance.onend = () => {
        if (ttsSessionIdRef.current !== sessionId) return;
        if (index + 1 >= chunks.length) {
          setIsSpeaking(false);
          setTtsLabel('TTS');
          return;
        }
        ttsPauseTimerRef.current = window.setTimeout(() => {
          speakChunkAt(index + 1);
        }, chunk.pauseAfterMs);
      };

      utterance.onerror = () => {
        if (ttsSessionIdRef.current !== sessionId) return;
        stopAllTtsPlayback();
      };

      window.speechSynthesis.speak(utterance);
    };

    speakChunkAt(0);
  }

  async function handleToggleSttPanel() {
    if (showSttPanel) {
      setShowSttPanel(false);
      return;
    }
    const text = await extractActivePageSpeechText();
    setSttReferenceText(text);
    setShowSttPanel(true);
  }

  const progressRatio = totalSteps <= 1 ? 1 : stepIdx / (totalSteps - 1);
  const thumbnailIndices: number[] = [];
  if (totalSteps <= 24) {
    for (let i = 0; i < totalSteps; i++) thumbnailIndices.push(i);
  } else {
    const stepStride = Math.ceil(totalSteps / 24);
    for (let i = 0; i < totalSteps; i += stepStride) thumbnailIndices.push(i);
    if (!thumbnailIndices.includes(stepIdx)) {
      thumbnailIndices.push(stepIdx);
      thumbnailIndices.sort((a, b) => a - b);
    }
    if (thumbnailIndices[thumbnailIndices.length - 1] !== totalSteps - 1) {
      thumbnailIndices.push(totalSteps - 1);
    }
  }

  return (
    <div
      ref={stageRef}
      role="dialog"
      aria-modal="true"
      aria-label={`Pembaca fluid ${book.title}`}
      data-testid={isEmbed ? 'lms-embed-reader' : 'standalone-reader'}
      onMouseMove={nudgeControlsVisible}
      className="fixed inset-0 z-50 fluid-reader-stage w-[100vw] h-[100dvh] wood-desk-backdrop overflow-y-auto overflow-x-hidden flex flex-col justify-between select-none"
    >
      {/* Natural Warm Wood Table Texture + Soft Reading Lamp Vignette */}
      <img
        src={libraryWoodBg}
        alt=""
        aria-hidden="true"
        referrerPolicy="no-referrer"
        className="fixed inset-0 w-full h-full object-cover select-none pointer-events-none"
      />
      <div
        aria-hidden="true"
        className="fixed inset-0 bg-gradient-to-b from-black/25 via-transparent to-black/35 pointer-events-none"
      />

      {/* Top Overlay Bar: Hanya tampil di mode baca mandiri (isEmbed == false) */}
      {!isEmbed && (
        <div
          className={`fixed top-0 inset-x-0 z-30 p-3 sm:p-5 flex items-center justify-between gap-3 pointer-events-none transition-opacity duration-200 ${
            controlsVisible || isMobile ? 'opacity-100' : 'opacity-65 hover:opacity-100'
          }`}
        >
          <button
            type="button"
            onClick={() => onClose?.()}
            data-testid="reader-back-btn"
            className="pointer-events-auto inline-flex items-center gap-2 px-4 py-2 min-h-[44px] rounded-xl bg-stone-950/80 hover:bg-stone-900 text-xs font-semibold text-white backdrop-blur-md border border-white/15 shadow-lg transition-all cursor-pointer"
          >
            <ArrowLeft className="w-4 h-4 shrink-0" />
            <span>Kembali ke Pustaka</span>
          </button>

          <div className="pointer-events-auto hidden sm:flex items-center px-4 py-2 min-h-[44px] rounded-xl bg-stone-950/75 backdrop-blur-md border border-white/15 shadow-lg text-xs font-medium text-stone-100 max-w-sm lg:max-w-md">
            <span className="truncate font-semibold">{book.title}</span>
          </div>
        </div>
      )}

      {/* Flanking Left Arrow (Desktop margin — never overlaps mobile page text) */}
      <button
        type="button"
        disabled={stepIdx <= 0 || isBusy}
        onClick={() => {
          nudgeControlsVisible();
          flipToStep(stepIdx - 1);
        }}
        aria-label="Halaman Sebelumnya"
        className={`hidden lg:inline-flex fixed left-4 lg:left-6 top-1/2 -translate-y-1/2 z-30 min-w-[44px] min-h-[44px] items-center justify-center rounded-full bg-stone-950/65 text-white hover:bg-stone-900 border border-white/15 backdrop-blur-md transition-all duration-200 disabled:opacity-0 disabled:pointer-events-none cursor-pointer shadow-xl ${
          controlsVisible ? 'opacity-85' : 'opacity-25 hover:opacity-100'
        }`}
      >
        <ChevronLeft className="w-5 h-5" />
      </button>

      {/* Main Stretch Full-Width Viewport Area */}
      <div
        className={`relative z-10 flex-1 w-full min-h-full flex items-start lg:items-center justify-center px-0 sm:px-1 lg:px-3 pb-24 lg:pb-3 ${
          !isEmbed ? 'pt-16 lg:pt-3' : 'pt-0 lg:pt-3'
        }`}
      >
        <canvas
          ref={canvasRef}
          onPointerDown={handlePointerDown}
          onPointerMove={handlePointerMove}
          onPointerUp={handlePointerUp}
          onPointerLeave={() => {
            if (hoverPeelingRef.current && !isAnimatingRef.current && !dragStateRef.current?.active && book) {
              hoverPeelingRef.current = false;
              renderFrame(book, stepIdx, null);
            }
          }}
          data-testid="pdf-canvas"
          title="Geser atau klik sisi kanan/kiri untuk membalik halaman"
          className="fluid-reader-canvas relative z-10 w-full h-auto object-fill lg:w-auto lg:max-w-full lg:max-h-full cursor-grab active:cursor-grabbing touch-pan-y"
        />
      </div>

      {/* Flanking Right Arrow (Desktop margin — never overlaps mobile/tablet page text) */}
      <button
        type="button"
        disabled={stepIdx + 1 >= totalSteps || isBusy}
        onClick={() => {
          nudgeControlsVisible();
          flipToStep(stepIdx + 1);
        }}
        aria-label="Halaman Berikutnya"
        className={`hidden lg:inline-flex fixed right-4 lg:right-6 top-1/2 -translate-y-1/2 z-30 min-w-[44px] min-h-[44px] items-center justify-center rounded-full bg-stone-950/65 text-white hover:bg-stone-900 border border-white/15 backdrop-blur-md transition-all duration-200 disabled:opacity-0 disabled:pointer-events-none cursor-pointer shadow-xl ${
          controlsVisible ? 'opacity-85' : 'opacity-25 hover:opacity-100'
        }`}
      >
        <ChevronRight className="w-5 h-5" />
      </button>

      {/* Transparent Hover-Fade Floating Action Dock */}
      <div
        data-testid="flipbook-bottom-menu"
        onMouseEnter={() => {
          hoverBarRef.current = true;
          setControlsVisible(true);
        }}
        onMouseLeave={() => {
          hoverBarRef.current = false;
          nudgeControlsVisible();
        }}
        className={`fixed bottom-3 sm:bottom-5 left-1/2 -translate-x-1/2 z-40 w-[94vw] max-w-3xl transition-all duration-200 ${
          controlsVisible || isMobile || showThumbnails || showTtsSettings || showSttPanel
            ? 'opacity-95 hover:opacity-100 translate-y-0'
            : 'opacity-25 hover:opacity-100 translate-y-0'
        }`}
      >
        {/* Optional Thumbnail Page Strip right above bottom bar */}
        {showThumbnails && (
          <div className="mb-2.5 bg-stone-950/92 backdrop-blur-md border border-white/15 rounded-xl p-2.5 flex items-center gap-2 overflow-x-auto shadow-2xl">
            {thumbnailIndices.map((idx) => {
              const label = isMobile
                ? idx === 0
                  ? 'Sampul'
                  : `Hal. ${idx + 1}`
                : idx === 0
                  ? 'Sampul (1)'
                  : getMagazineBookSpread(effectiveContentPagesCount, idx).displayLabel
                      .split('/')[0]
                      .trim();
              return (
                <button
                  key={idx}
                  type="button"
                  onClick={() => {
                    flipToStep(idx);
                    setShowThumbnails(false);
                  }}
                  className={`px-3 py-1.5 min-h-[44px] text-xs font-mono rounded-lg border cursor-pointer whitespace-nowrap shrink-0 transition-colors ${
                    idx === stepIdx
                      ? 'bg-amber-500 text-stone-950 border-amber-400 font-bold'
                      : 'bg-white/10 text-stone-100 border-white/15 hover:bg-white/20'
                  }`}
                >
                  {label}
                </button>
              );
            })}
          </div>
        )}

        {showSttPanel && (
          <ReadingAssessmentPanel
            referenceText={sttReferenceText || activeSpeechText}
            bookLanguage={book.language}
            onClose={() => setShowSttPanel(false)}
          />
        )}

        {showTtsSettings && (
          <div
            data-testid="tts-settings-popover"
            className="mb-2.5 bg-stone-950/95 backdrop-blur-md border border-white/15 rounded-2xl p-3.5 text-stone-100 shadow-2xl grid grid-cols-1 sm:grid-cols-3 gap-3 text-xs"
          >
            <label className="flex flex-col gap-1">
              <div className="flex items-center justify-between text-stone-300">
                <span>Kecepatan (Rate)</span>
                <span className="font-mono text-amber-300">{ttsRate.toFixed(1)}x</span>
              </div>
              <input
                type="range"
                min={0.7}
                max={1.5}
                step={0.1}
                value={ttsRate}
                onChange={(e) => setTtsRate(Number(e.target.value))}
                className="accent-teal-400 cursor-pointer"
              />
            </label>
            <label className="flex flex-col gap-1">
              <div className="flex items-center justify-between text-stone-300">
                <span>Nada (Pitch)</span>
                <span className="font-mono text-amber-300">{ttsPitch.toFixed(1)}</span>
              </div>
              <input
                type="range"
                min={0.7}
                max={1.4}
                step={0.1}
                value={ttsPitch}
                onChange={(e) => setTtsPitch(Number(e.target.value))}
                className="accent-teal-400 cursor-pointer"
              />
            </label>
            <label className="flex flex-col gap-1">
              <div className="flex items-center justify-between text-stone-300">
                <span>Volume</span>
                <span className="font-mono text-amber-300">{Math.round(ttsVolume * 100)}%</span>
              </div>
              <input
                type="range"
                min={0.2}
                max={1.0}
                step={0.1}
                value={ttsVolume}
                onChange={(e) => setTtsVolume(Number(e.target.value))}
                className="accent-teal-400 cursor-pointer"
              />
            </label>
          </div>
        )}

        {ttsError && (
          <div
            data-testid="tts-error-banner"
            className="mb-2.5 bg-stone-950/92 backdrop-blur-md border border-amber-400/35 rounded-xl px-3.5 py-2.5 flex items-center justify-between gap-2 text-xs text-amber-100 shadow-2xl"
          >
            <span className="flex-1 leading-relaxed">{ttsError}</span>
            <button
              type="button"
              onClick={() => setTtsError(null)}
              className="px-2.5 py-1.5 min-h-[36px] rounded-lg bg-white/10 hover:bg-white/20 text-stone-200 cursor-pointer shrink-0"
            >
              Tutup
            </button>
          </div>
        )}

        <div className="bg-stone-950/82 backdrop-blur-md text-white border border-white/15 rounded-2xl shadow-2xl overflow-hidden">
          {/* Interactive Scrubber Progress Track */}
          <div className="px-4 pt-2">
            <input
              type="range"
              aria-label="Lompat ke halaman flipbook"
              min={0}
              max={Math.max(0, totalSteps - 1)}
              value={stepIdx}
              onChange={(e) => flipToStep(Number(e.target.value))}
              style={{
                background: `linear-gradient(to right, #f59e0b ${progressRatio * 100}%, rgba(255,255,255,0.2) ${progressRatio * 100}%)`,
              }}
              className="w-full h-1.5 rounded-full appearance-none cursor-pointer accent-amber-400"
            />
          </div>

          <div className="px-3 sm:px-4 py-2 flex flex-wrap items-center justify-between gap-2">
            <div className="flex items-center gap-1.5 sm:gap-2 min-w-0">
              <button
                type="button"
                disabled={stepIdx <= 0 || isBusy}
                onClick={() => flipToStep(stepIdx - 1)}
                aria-label="Halaman sebelumnya"
                className="lg:hidden min-w-[44px] min-h-[44px] flex items-center justify-center text-stone-100 hover:bg-white/10 rounded-xl disabled:opacity-30 cursor-pointer"
              >
                <ChevronLeft className="w-5 h-5" />
              </button>
              <span
                data-testid="flipbook-page-indicator"
                className="text-xs font-mono font-semibold tabular-nums text-white px-2.5 py-1.5 rounded-lg bg-white/10 border border-white/15 whitespace-nowrap"
              >
                {displayLabel}
              </span>
              <button
                type="button"
                disabled={stepIdx + 1 >= totalSteps || isBusy}
                onClick={() => flipToStep(stepIdx + 1)}
                aria-label="Halaman berikutnya"
                className="lg:hidden min-w-[44px] min-h-[44px] flex items-center justify-center text-stone-100 hover:bg-white/10 rounded-xl disabled:opacity-30 cursor-pointer"
              >
                <ChevronRight className="w-5 h-5" />
              </button>
              <span className="hidden md:inline text-xs text-stone-300 truncate max-w-[160px]">
                {book.title}
              </span>
            </div>

            <div className="flex items-center gap-1 sm:gap-1.5">
              <button
                type="button"
                onClick={() => setZoom((z) => Math.max(0.8, Number((z - 0.1).toFixed(2))))}
                aria-label="Perkecil buku"
                className="hidden sm:flex min-w-[44px] min-h-[44px] items-center justify-center text-stone-200 hover:bg-white/10 rounded-xl cursor-pointer"
              >
                <ZoomOut className="w-4 h-4" />
              </button>
              <span className="hidden sm:inline-block text-[11px] font-mono tabular-nums text-stone-300 w-10 text-center">
                {Math.round(zoom * 100)}%
              </span>
              <button
                type="button"
                onClick={() => setZoom((z) => Math.min(1.25, Number((z + 0.1).toFixed(2))))}
                aria-label="Perbesar buku"
                className="hidden sm:flex min-w-[44px] min-h-[44px] items-center justify-center text-stone-200 hover:bg-white/10 rounded-xl cursor-pointer"
              >
                <ZoomIn className="w-4 h-4" />
              </button>

              <button
                type="button"
                onClick={() => setShowThumbnails((s) => !s)}
                aria-label="Daftar halaman"
                className={`min-w-[44px] min-h-[44px] flex items-center justify-center rounded-xl cursor-pointer ${
                  showThumbnails ? 'bg-amber-500 text-stone-950' : 'text-stone-200 hover:bg-white/10'
                }`}
              >
                <LayoutGrid className="w-4 h-4" />
              </button>

              <button
                type="button"
                onClick={() => setShowTtsSettings((s) => !s)}
                aria-label="Pengaturan suara TTS"
                data-testid="tts-settings-btn"
                className={`min-w-[44px] min-h-[44px] flex items-center justify-center rounded-xl cursor-pointer ${
                  showTtsSettings ? 'bg-teal-500 text-stone-950' : 'text-stone-200 hover:bg-white/10'
                }`}
              >
                <SlidersHorizontal className="w-4 h-4" />
              </button>

              <button
                type="button"
                onClick={handleToggleTts}
                data-testid="tts-toggle-btn"
                title="Bacakan halaman dengan SpeechSynthesis bawaan perangkat"
                className={`min-w-[44px] min-h-[44px] inline-flex items-center justify-center gap-1.5 px-3.5 py-2 text-xs font-semibold rounded-xl transition-colors cursor-pointer whitespace-nowrap ${
                  isSpeaking
                    ? 'bg-rose-600 text-white hover:bg-rose-700'
                    : 'bg-teal-600 text-white hover:bg-teal-500'
                }`}
              >
                {isSpeaking ? <VolumeX className="w-4 h-4" /> : <Volume2 className="w-4 h-4" />}
                <span>{ttsLabel}</span>
              </button>

              <button
                type="button"
                onClick={handleToggleSttPanel}
                data-testid="stt-toggle-btn"
                aria-label="Uji Kelancaran Baca STT"
                className={`min-w-[44px] min-h-[44px] inline-flex items-center justify-center gap-1.5 px-3 py-2 text-xs font-semibold rounded-xl transition-colors cursor-pointer whitespace-nowrap ${
                  showSttPanel
                    ? 'bg-emerald-500 text-stone-950'
                    : 'bg-white/10 text-stone-100 hover:bg-white/20'
                }`}
              >
                <Mic className="w-4 h-4" />
                <span className="hidden sm:inline">STT</span>
              </button>

              {pdfProxyUrl && (
                <a
                  href={pdfProxyUrl}
                  target="_blank"
                  rel="noreferrer"
                  data-testid="open-pdf-link"
                  className="min-w-[44px] min-h-[44px] inline-flex items-center justify-center gap-1 px-3 py-2 text-xs font-semibold bg-amber-500/90 hover:bg-amber-400 rounded-xl text-stone-950 whitespace-nowrap"
                >
                  <FileText className="w-4 h-4" />
                  <span className="hidden sm:inline">{pdfLoading ? 'Memuat...' : 'PDF'}</span>
                </a>
              )}

              {!isEmbed && (
                <a
                  href={embedUrl}
                  target="_blank"
                  rel="noreferrer"
                  className="hidden sm:inline-flex min-h-[44px] items-center gap-1 px-3 py-2 text-xs font-medium bg-white/10 hover:bg-white/20 rounded-xl text-stone-100 whitespace-nowrap"
                >
                  <span>Embed</span>
                  <ExternalLink className="w-3.5 h-3.5" />
                </a>
              )}
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}

export function PdfReaderModal({ book, onClose }: PdfReaderModalProps) {
  if (!book) return null;
  return <ReaderView book={book} isEmbed={false} onClose={onClose} />;
}

