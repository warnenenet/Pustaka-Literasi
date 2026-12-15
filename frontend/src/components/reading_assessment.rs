use dioxus::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use strsim::levenshtein;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    IdleDeadline, IdleRequestOptions, SpeechRecognition, SpeechRecognitionError,
    SpeechRecognitionErrorCode, SpeechRecognitionEvent,
};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReadingFluencyScore {
    pub reference_words: usize,
    pub spoken_words: usize,
    pub correct_words: usize,
    pub accuracy_percent: u8,
    pub wcpm: u32,
}

fn normalize_words(input: &str) -> Vec<String> {
    input
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() || c.is_whitespace() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .map(str::to_string)
        .collect()
}

pub fn compute_fluency_score(
    reference_text: &str,
    spoken_text: &str,
    elapsed_ms: f64,
) -> ReadingFluencyScore {
    let ref_words = normalize_words(reference_text);
    let spoken_words = normalize_words(spoken_text);

    if ref_words.is_empty() || spoken_words.is_empty() {
        return ReadingFluencyScore {
            reference_words: ref_words.len(),
            spoken_words: spoken_words.len(),
            correct_words: 0,
            accuracy_percent: 0,
            wcpm: 0,
        };
    }

    let compared_len = spoken_words.len().min(ref_words.len()).max(1);
    let ref_slice = ref_words[..compared_len].join(" ");
    let spoken_joined = spoken_words.join(" ");

    let distance = levenshtein(&ref_slice, &spoken_joined);
    let max_len = ref_slice.chars().count().max(spoken_joined.chars().count()).max(1);
    let ratio = (1.0 - (distance as f64 / max_len as f64)).clamp(0.0, 1.0);
    let accuracy_percent = (ratio * 100.0).round() as u8;

    let mut remaining = ref_words[..compared_len].to_vec();
    let mut correct_words = 0usize;
    for w in &spoken_words {
        if let Some(pos) = remaining.iter().position(|rw| rw == w) {
            correct_words += 1;
            remaining.remove(pos);
        }
    }

    let wcpm = if elapsed_ms >= 1000.0 {
        let minutes = elapsed_ms / 60_000.0;
        ((correct_words as f64) / minutes).round() as u32
    } else {
        0
    };

    ReadingFluencyScore {
        reference_words: ref_words.len(),
        spoken_words: spoken_words.len(),
        correct_words,
        accuracy_percent,
        wcpm,
    }
}

struct RecognitionSession {
    recognition: SpeechRecognition,
    _on_result: Closure<dyn FnMut(SpeechRecognitionEvent)>,
    _on_error: Closure<dyn FnMut(SpeechRecognitionError)>,
    _on_end: Closure<dyn FnMut()>,
}

fn has_speech_recognition_support() -> bool {
    let Some(win) = web_sys::window() else {
        return false;
    };
    let has_std = js_sys::Reflect::get(&win, &JsValue::from_str("SpeechRecognition"))
        .ok()
        .map(|v| !v.is_undefined() && !v.is_null())
        .unwrap_or(false);
    let has_webkit = js_sys::Reflect::get(&win, &JsValue::from_str("webkitSpeechRecognition"))
        .ok()
        .map(|v| !v.is_undefined() && !v.is_null())
        .unwrap_or(false);
    has_std || has_webkit
}

fn is_mobile_or_android_ua() -> bool {
    let Some(win) = web_sys::window() else {
        return false;
    };
    let ua = js_sys::Reflect::get(&win, &JsValue::from_str("navigator"))
        .ok()
        .and_then(|nav| js_sys::Reflect::get(&nav, &JsValue::from_str("userAgent")).ok())
        .and_then(|v| v.as_string())
        .unwrap_or_default()
        .to_lowercase();
    ua.contains("android")
        || ua.contains("mobile")
        || ua.contains("iphone")
        || ua.contains("ipad")
}

fn create_speech_recognition() -> Option<SpeechRecognition> {
    let win = web_sys::window()?;
    let ctor_val = js_sys::Reflect::get(&win, &JsValue::from_str("SpeechRecognition"))
        .ok()
        .filter(|v| !v.is_undefined() && !v.is_null())
        .or_else(|| {
            js_sys::Reflect::get(&win, &JsValue::from_str("webkitSpeechRecognition"))
                .ok()
                .filter(|v| !v.is_undefined() && !v.is_null())
        })?;
    let ctor: js_sys::Function = ctor_val.dyn_into().ok()?;
    let instance = js_sys::Reflect::construct(&ctor, &js_sys::Array::new()).ok()?;
    instance.dyn_into::<SpeechRecognition>().ok()
}

#[component]
pub fn ReadingAssessment(
    reference_text: String,
    #[props(default = "id-ID".to_string())] lang: String,
    on_close: EventHandler<()>,
) -> Element {
    let stt_supported = use_hook(has_speech_recognition_support);
    let mut is_listening = use_signal(|| false);
    let mut final_transcript = use_signal(String::new);
    let mut interim_transcript = use_signal(String::new);
    let mut score = use_signal(ReadingFluencyScore::default);
    let mut error_message = use_signal(|| None::<String>);
    let mut start_ms = use_signal(|| 0.0_f64);

    let session_holder: Rc<RefCell<Option<RecognitionSession>>> =
        use_hook(|| Rc::new(RefCell::new(None)));
    let idle_closure_holder: Rc<RefCell<Option<(u32, Closure<dyn FnMut(IdleDeadline)>)>>> =
        use_hook(|| Rc::new(RefCell::new(None)));

    let cleanup_idle = {
        let idle_holder = idle_closure_holder.clone();
        move || {
            if let Some((handle, _cb)) = idle_holder.borrow_mut().take() {
                if let Some(win) = web_sys::window() {
                    win.cancel_idle_callback(handle);
                }
            }
        }
    };

    let mut stop_recognition = {
        let holder = session_holder.clone();
        let cleanup_idle_fn = cleanup_idle.clone();
        move || {
            cleanup_idle_fn();
            if let Some(session) = holder.borrow_mut().take() {
                session.recognition.set_onresult(None);
                session.recognition.set_onerror(None);
                session.recognition.set_onend(None);
                let _ = session.recognition.stop();
            }
            is_listening.set(false);
        }
    };

    let drop_session = session_holder.clone();
    let drop_idle = idle_closure_holder.clone();
    use_drop(move || {
        if let Some((handle, _cb)) = drop_idle.borrow_mut().take() {
            if let Some(win) = web_sys::window() {
                win.cancel_idle_callback(handle);
            }
        }
        if let Some(session) = drop_session.borrow_mut().take() {
            session.recognition.set_onresult(None);
            session.recognition.set_onerror(None);
            session.recognition.set_onend(None);
            let _ = session.recognition.stop();
        }
    });

    // Hitung skor WCPM + Levenshtein lewat requestIdleCallback agar tidak membebani UI (RAM 2GB)
    let schedule_idle_scoring = {
        let ref_copy = reference_text.clone();
        let idle_holder = idle_closure_holder.clone();
        move |spoken: String| {
            if let Some((prev_handle, _)) = idle_holder.borrow_mut().take() {
                if let Some(win) = web_sys::window() {
                    win.cancel_idle_callback(prev_handle);
                }
            }
            let Some(win) = web_sys::window() else {
                return;
            };
            let started = *start_ms.peek();
            let now = win.performance().map(|p| p.now()).unwrap_or(0.0);
            let elapsed = if started > 0.0 {
                (now - started).max(0.0)
            } else {
                0.0
            };
            let ref_for_idle = ref_copy.clone();

            let spoken_for_idle = spoken.clone();
            let cb = Closure::<dyn FnMut(IdleDeadline)>::new(move |_deadline: IdleDeadline| {
                let computed = compute_fluency_score(&ref_for_idle, &spoken_for_idle, elapsed);
                score.set(computed);
            });

            let opts = IdleRequestOptions::new();
            opts.set_timeout(250);
            if let Ok(handle) = win.request_idle_callback_with_options(
                cb.as_ref().unchecked_ref(),
                &opts,
            ) {
                *idle_holder.borrow_mut() = Some((handle, cb));
            } else {
                let computed = compute_fluency_score(&ref_copy, &spoken, elapsed);
                score.set(computed);
            }
        }
    };

    let toggle_stt = {
        let holder = session_holder.clone();
        let mut stop_fn = stop_recognition.clone();
        let schedule_fn = schedule_idle_scoring.clone();
        let stt_lang = if lang.trim().is_empty() {
            "id-ID".to_string()
        } else {
            lang.clone()
        };
        move |_| {
            if is_listening() {
                stop_fn();
                return;
            }

            error_message.set(None);
            let Some(recognition) = create_speech_recognition() else {
                error_message.set(Some("STT tidak didukung browser ini.".to_string()));
                return;
            };

            // Gunakan continuous = false pada Chrome Android / mobile agar jauh lebih stabil
            let use_continuous = !is_mobile_or_android_ua();
            let _ = recognition.set_continuous(use_continuous);
            recognition.set_interim_results(true);
            recognition.set_lang(&stt_lang);

            if *start_ms.peek() <= 0.0 {
                if let Some(now) = web_sys::window()
                    .and_then(|w| w.performance())
                    .map(|p| p.now())
                {
                    start_ms.set(now);
                }
            }

            let mut schedule_on_result = schedule_fn.clone();
            let on_result = Closure::<dyn FnMut(SpeechRecognitionEvent)>::new(
                move |evt: SpeechRecognitionEvent| {
                    // TODO: verifikasi dengan cargo check (evt.results() pada versi web-sys aktif)
                    if let Some(results) = evt.results() {
                        let len = results.length();
                        let start_idx = evt.result_index();
                        let mut acc_final = final_transcript.peek().clone();
                        let mut interim = String::new();

                        for i in start_idx..len {
                            if let Some(res) = results.get(i) {
                                if let Some(alt) = res.get(0) {
                                    let text = alt.transcript();
                                    if res.is_final() {
                                        if !acc_final.is_empty() {
                                            acc_final.push(' ');
                                        }
                                        acc_final.push_str(text.trim());
                                    } else {
                                        if !interim.is_empty() {
                                            interim.push(' ');
                                        }
                                        interim.push_str(text.trim());
                                    }
                                }
                            }
                        }

                        final_transcript.set(acc_final.clone());
                        interim_transcript.set(interim.clone());
                        let combined = format!("{} {}", acc_final, interim).trim().to_string();
                        schedule_on_result(combined);
                    }
                },
            );

            let on_error = Closure::<dyn FnMut(SpeechRecognitionError)>::new(
                move |evt: SpeechRecognitionError| {
                    let msg = match evt.error() {
                        SpeechRecognitionErrorCode::NotAllowed
                        | SpeechRecognitionErrorCode::ServiceNotAllowed => {
                            "Izin mikrofon ditolak (not-allowed). Aktifkan izin mikrofon di browser.".to_string()
                        }
                        SpeechRecognitionErrorCode::NoSpeech => {
                            "Tidak ada suara terdeteksi (no-speech). Coba ulangi lebih dekat ke mikrofon.".to_string()
                        }
                        SpeechRecognitionErrorCode::LanguageNotSupported => {
                            "Bahasa id-ID tidak didukung oleh layanan STT perangkat ini (language-not-supported).".to_string()
                        }
                        SpeechRecognitionErrorCode::AudioCapture => {
                            "Perangkat mikrofon tidak tersedia (audio-capture).".to_string()
                        }
                        SpeechRecognitionErrorCode::Network => {
                            "Koneksi ke layanan pengenalan suara terputus (network).".to_string()
                        }
                        other => format!("STT berhenti: {:?}", other),
                    };
                    error_message.set(Some(msg));
                    is_listening.set(false);
                },
            );

            let mut schedule_on_end = schedule_fn.clone();
            let on_end = Closure::<dyn FnMut()>::new(move || {
                is_listening.set(false);
                let mut spoken_final = final_transcript.peek().clone();
                let trailing_interim = interim_transcript.peek().clone();
                if !trailing_interim.trim().is_empty() {
                    if !spoken_final.is_empty() {
                        spoken_final.push(' ');
                    }
                    spoken_final.push_str(trailing_interim.trim());
                    final_transcript.set(spoken_final.clone());
                    interim_transcript.set(String::new());
                }
                if !spoken_final.trim().is_empty() {
                    schedule_on_end(spoken_final);
                }
            });

            recognition.set_onresult(Some(on_result.as_ref().unchecked_ref()));
            recognition.set_onerror(Some(on_error.as_ref().unchecked_ref()));
            recognition.set_onend(Some(on_end.as_ref().unchecked_ref()));

            if recognition.start().is_ok() {
                *holder.borrow_mut() = Some(RecognitionSession {
                    recognition,
                    _on_result: on_result,
                    _on_error: on_error,
                    _on_end: on_end,
                });
                is_listening.set(true);
            } else {
                error_message.set(Some("Gagal mengaktifkan mikrofon STT.".to_string()));
            }
        }
    };

    let current = score();
    let combined_text = format!("{} {}", final_transcript(), interim_transcript())
        .trim()
        .to_string();

    rsx! {
        div { class: "mb-2.5 bg-stone-950/95 backdrop-blur-md border border-white/15 rounded-2xl p-3.5 text-stone-100 shadow-2xl space-y-3",
            div { class: "flex items-center justify-between gap-2",
                div {
                    p { class: "text-xs font-bold text-amber-300 uppercase tracking-wide",
                        "Evaluasi Kelancaran Baca (STT Native)"
                    }
                    p { class: "text-[11px] text-stone-400",
                        "Zero-download OS SpeechRecognition • Levenshtein & WCPM"
                    }
                }
                button {
                    r#type: "button",
                    onclick: move |_| {
                        stop_recognition();
                        on_close.call(());
                    },
                    class: "px-2.5 py-1.5 min-h-[36px] rounded-lg bg-white/10 hover:bg-white/20 text-xs text-stone-200 cursor-pointer",
                    "Tutup"
                }
            }

            div { class: "grid grid-cols-3 gap-2 text-center",
                div { class: "rounded-xl bg-white/5 border border-white/10 px-2 py-2",
                    div { class: "text-[10px] text-stone-400 uppercase", "Kecepatan" }
                    div { class: "text-sm font-mono font-bold text-teal-300", "{current.wcpm} WCPM" }
                }
                div { class: "rounded-xl bg-white/5 border border-white/10 px-2 py-2",
                    div { class: "text-[10px] text-stone-400 uppercase", "Akurasi" }
                    div { class: "text-sm font-mono font-bold text-amber-300", "{current.accuracy_percent}%" }
                }
                div { class: "rounded-xl bg-white/5 border border-white/10 px-2 py-2",
                    div { class: "text-[10px] text-stone-400 uppercase", "Kata Cocok" }
                    div { class: "text-sm font-mono font-bold text-stone-100",
                        "{current.correct_words} / {current.reference_words}"
                    }
                }
            }

            if !stt_supported {
                div { class: "rounded-xl bg-amber-950/70 border border-amber-500/40 px-3 py-2.5 text-xs text-amber-200 flex items-center justify-between gap-2",
                    span { class: "font-semibold", "STT tidak didukung browser ini" }
                    span { class: "text-[11px] text-amber-300/80", "Gunakan Chrome / Edge" }
                }
            } else {
                if let Some(err) = error_message() {
                    p { class: "text-xs text-rose-300 bg-rose-950/60 border border-rose-500/30 rounded-lg px-3 py-2",
                        "{err}"
                    }
                }

                div { class: "rounded-xl bg-black/40 border border-white/10 px-3 py-2 max-h-20 overflow-y-auto text-xs text-stone-200",
                    if combined_text.is_empty() {
                        span { class: "text-stone-500 italic", "Tekan Mulai Rekam lalu baca halaman ini..." }
                    } else {
                        "{combined_text}"
                    }
                }

                button {
                    r#type: "button",
                    onclick: toggle_stt,
                    class: format!(
                        "w-full min-h-[44px] px-4 py-2 rounded-xl text-xs font-semibold cursor-pointer transition-colors {}",
                        if is_listening() { "bg-rose-600 hover:bg-rose-700 text-white" } else { "bg-emerald-600 hover:bg-emerald-500 text-white" }
                    ),
                    if is_listening() { "Hentikan STT" } else { "Mulai Rekam Baca" }
                }
            }
        }
    }
}
