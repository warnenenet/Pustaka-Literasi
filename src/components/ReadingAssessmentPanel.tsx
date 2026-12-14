import { useCallback, useEffect, useRef, useState } from 'react';
import { Mic, MicOff, RotateCcw, X } from 'lucide-react';
import {
  detectLanguageFromText,
  evaluateReadingFluency,
  type ReadingFluencyMetrics,
} from '../lib/libraryLogic';

interface BrowserSpeechRecognitionAlternative {
  transcript: string;
  confidence: number;
}

interface BrowserSpeechRecognitionResult {
  isFinal: boolean;
  length: number;
  [index: number]: BrowserSpeechRecognitionAlternative;
}

interface BrowserSpeechRecognitionResultList {
  length: number;
  [index: number]: BrowserSpeechRecognitionResult;
}

interface BrowserSpeechRecognitionEvent extends Event {
  resultIndex: number;
  results: BrowserSpeechRecognitionResultList;
}

interface BrowserSpeechRecognitionErrorEvent extends Event {
  error: string;
}

interface BrowserSpeechRecognition extends EventTarget {
  continuous: boolean;
  interimResults: boolean;
  lang: string;
  onresult: ((ev: BrowserSpeechRecognitionEvent) => void) | null;
  onerror: ((ev: BrowserSpeechRecognitionErrorEvent) => void) | null;
  onend: (() => void) | null;
  start: () => void;
  stop: () => void;
  abort: () => void;
}

type SpeechRecognitionCtor = new () => BrowserSpeechRecognition;

interface ReadingAssessmentPanelProps {
  referenceText: string;
  bookLanguage?: string | null;
  onClose: () => void;
}

function getSpeechRecognitionCtor(): SpeechRecognitionCtor | null {
  if (typeof window === 'undefined') return null;
  const win = window as unknown as {
    SpeechRecognition?: SpeechRecognitionCtor;
    webkitSpeechRecognition?: SpeechRecognitionCtor;
  };
  return win.SpeechRecognition || win.webkitSpeechRecognition || null;
}

export function ReadingAssessmentPanel({
  referenceText,
  bookLanguage,
  onClose,
}: ReadingAssessmentPanelProps) {
  const recognitionRef = useRef<BrowserSpeechRecognition | null>(null);
  const startTimeRef = useRef<number>(0);
  const idleHandleRef = useRef<number | null>(null);
  const idleIsNativeRef = useRef(false);

  const [isListening, setIsListening] = useState(false);
  const [finalTranscript, setFinalTranscript] = useState('');
  const [interimTranscript, setInterimTranscript] = useState('');
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [metrics, setMetrics] = useState<ReadingFluencyMetrics>(() =>
    evaluateReadingFluency(referenceText, '', 0),
  );

  const sttSupported = Boolean(getSpeechRecognitionCtor());
  const detectedLang = detectLanguageFromText(referenceText, bookLanguage);
  const sttLang = detectedLang === 'en' ? 'en-US' : 'id-ID';

  const cancelScheduledIdle = useCallback(() => {
    if (idleHandleRef.current === null) return;
    if (idleIsNativeRef.current && typeof window !== 'undefined' && 'cancelIdleCallback' in window) {
      (window as unknown as { cancelIdleCallback: (id: number) => void }).cancelIdleCallback(
        idleHandleRef.current,
      );
    } else {
      globalThis.clearTimeout(idleHandleRef.current);
    }
    idleHandleRef.current = null;
  }, []);

  const scheduleFluencyScoring = useCallback(
    (transcriptText: string) => {
      cancelScheduledIdle();
      const runCompute = () => {
        const elapsed = startTimeRef.current > 0 ? performance.now() - startTimeRef.current : 0;
        setMetrics(evaluateReadingFluency(referenceText, transcriptText, elapsed));
      };

      if (typeof window !== 'undefined' && 'requestIdleCallback' in window) {
        idleIsNativeRef.current = true;
        idleHandleRef.current = (
          window as unknown as {
            requestIdleCallback: (cb: () => void, opts?: { timeout: number }) => number;
          }
        ).requestIdleCallback(runCompute, { timeout: 250 });
      } else {
        idleIsNativeRef.current = false;
        idleHandleRef.current = globalThis.setTimeout(runCompute, 16) as unknown as number;
      }
    },
    [referenceText, cancelScheduledIdle],
  );

  const stopRecognition = useCallback(() => {
    cancelScheduledIdle();
    const rec = recognitionRef.current;
    if (rec) {
      rec.onresult = null;
      rec.onerror = null;
      rec.onend = null;
      try {
        rec.stop();
      } catch {
        // Ignore if already stopped
      }
      recognitionRef.current = null;
    }
    setIsListening(false);
  }, [cancelScheduledIdle]);

  useEffect(() => {
    return () => {
      stopRecognition();
    };
  }, [stopRecognition]);

  useEffect(() => {
    scheduleFluencyScoring(`${finalTranscript} ${interimTranscript}`.trim());
  }, [referenceText, finalTranscript, interimTranscript, scheduleFluencyScoring]);

  function handleStartOrStop() {
    if (isListening) {
      stopRecognition();
      return;
    }

    const Ctor = getSpeechRecognitionCtor();
    if (!Ctor) {
      setErrorMsg(
        'Browser ini tidak mendukung Web SpeechRecognition bawaan perangkat (gunakan Chrome/Edge/Safari modern).',
      );
      return;
    }

    setErrorMsg(null);
    const rec = new Ctor();
    rec.continuous = true;
    rec.interimResults = true;
    rec.lang = sttLang;

    if (startTimeRef.current === 0) {
      startTimeRef.current = performance.now();
    }

    let accumulatedFinal = finalTranscript;

    rec.onresult = (event) => {
      let interim = '';
      for (let i = event.resultIndex; i < event.results.length; i++) {
        const res = event.results[i];
        const piece = res[0]?.transcript || '';
        if (res.isFinal) {
          accumulatedFinal = `${accumulatedFinal} ${piece}`.trim();
          setFinalTranscript(accumulatedFinal);
        } else {
          interim = `${interim} ${piece}`.trim();
        }
      }
      setInterimTranscript(interim);
      scheduleFluencyScoring(`${accumulatedFinal} ${interim}`.trim());
    };

    rec.onerror = (ev) => {
      if (ev.error !== 'aborted') {
        setErrorMsg(`Pengenalan suara berhenti (${ev.error}). Pastikan izin mikrofon aktif.`);
      }
      stopRecognition();
    };

    rec.onend = () => {
      setIsListening(false);
    };

    try {
      recognitionRef.current = rec;
      rec.start();
      setIsListening(true);
    } catch {
      setErrorMsg('Gagal memulai mikrofon SpeechRecognition.');
      stopRecognition();
    }
  }

  function handleReset() {
    stopRecognition();
    startTimeRef.current = 0;
    setFinalTranscript('');
    setInterimTranscript('');
    setErrorMsg(null);
    setMetrics(evaluateReadingFluency(referenceText, '', 0));
  }

  const combinedTranscript = `${finalTranscript} ${interimTranscript}`.trim();

  return (
    <div
      data-testid="reading-assessment-panel"
      className="mb-2.5 bg-stone-950/95 backdrop-blur-md border border-white/15 rounded-2xl p-3.5 text-stone-100 shadow-2xl space-y-3"
    >
      <div className="flex items-center justify-between gap-2">
        <div>
          <p className="text-xs font-bold text-amber-300 tracking-wide uppercase">
            Uji Kelancaran Membaca (STT Native)
          </p>
          <p className="text-[11px] text-stone-400">
            Zero-download mesin OS ({sttLang}) • Levenshtein + WCPM real-time
          </p>
        </div>
        <button
          type="button"
          onClick={() => {
            stopRecognition();
            onClose();
          }}
          aria-label="Tutup panel STT"
          className="min-w-[36px] min-h-[36px] flex items-center justify-center rounded-lg bg-white/10 hover:bg-white/20 text-stone-200 cursor-pointer"
        >
          <X className="w-4 h-4" />
        </button>
      </div>

      {/* Real-time Fluency Metrics */}
      <div className="grid grid-cols-3 gap-2 text-center">
        <div className="rounded-xl bg-white/5 border border-white/10 px-2.5 py-2">
          <div className="text-[10px] text-stone-400 uppercase">Kecepatan</div>
          <div className="text-sm font-mono font-bold text-teal-300" data-testid="stt-wcpm">
            {metrics.wcpm} WCPM
          </div>
        </div>
        <div className="rounded-xl bg-white/5 border border-white/10 px-2.5 py-2">
          <div className="text-[10px] text-stone-400 uppercase">Akurasi</div>
          <div className="text-sm font-mono font-bold text-amber-300" data-testid="stt-accuracy">
            {metrics.accuracyPercent}%
          </div>
        </div>
        <div className="rounded-xl bg-white/5 border border-white/10 px-2.5 py-2">
          <div className="text-[10px] text-stone-400 uppercase">Kata Benar</div>
          <div className="text-sm font-mono font-bold text-stone-100">
            {metrics.correctWords} / {metrics.totalReferenceWords}
          </div>
        </div>
      </div>

      {errorMsg && (
        <p className="text-xs text-rose-300 bg-rose-950/60 border border-rose-500/30 rounded-lg px-3 py-2">
          {errorMsg}
        </p>
      )}

      {!sttSupported && !errorMsg && (
        <p className="text-xs text-amber-200 bg-amber-950/50 border border-amber-500/30 rounded-lg px-3 py-2">
          Web SpeechRecognition belum tersedia di peramban ini.
        </p>
      )}

      <div className="rounded-xl bg-black/40 border border-white/10 px-3 py-2 max-h-20 overflow-y-auto text-xs leading-relaxed text-stone-200">
        {combinedTranscript || (
          <span className="text-stone-500 italic">
            Tekan Mulai Rekam lalu bacakan teks halaman dengan suara lantang...
          </span>
        )}
      </div>

      <div className="flex items-center justify-between gap-2">
        <button
          type="button"
          onClick={handleStartOrStop}
          data-testid="stt-record-btn"
          className={`flex-1 min-h-[44px] inline-flex items-center justify-center gap-2 px-4 py-2 rounded-xl text-xs font-semibold cursor-pointer transition-colors ${
            isListening
              ? 'bg-rose-600 hover:bg-rose-700 text-white'
              : 'bg-emerald-600 hover:bg-emerald-500 text-white'
          }`}
        >
          {isListening ? <MicOff className="w-4 h-4" /> : <Mic className="w-4 h-4" />}
          <span>{isListening ? 'Hentikan STT' : 'Mulai Rekam Baca'}</span>
        </button>
        <button
          type="button"
          onClick={handleReset}
          aria-label="Reset skor STT"
          className="min-w-[44px] min-h-[44px] inline-flex items-center justify-center px-3 py-2 rounded-xl bg-white/10 hover:bg-white/20 text-stone-200 cursor-pointer"
        >
          <RotateCcw className="w-4 h-4" />
        </button>
      </div>
    </div>
  );
}
