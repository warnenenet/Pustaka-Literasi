use crate::app::Route;
use crate::components::reading_assessment::ReadingAssessment;
use dioxus::prelude::*;
use gloo_net::http::Request;
use gloo_timers::future::TimeoutFuture;
use pdfium_render::prelude::*;
use shared::DigitalBook;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use uuid::Uuid;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{Clamped, JsCast};
use wasm_bindgen_futures::spawn_local;
use web_sys::{
    CanvasRenderingContext2d, EventTarget, HtmlCanvasElement, ImageData, SpeechSynthesisUtterance,
    TouchEvent,
};

#[derive(Clone, Debug)]
struct SpeechChunk {
    text: String,
    pause_ms: u32,
}

fn split_sentences_with_pauses(raw: &str) -> Vec<SpeechChunk> {
    let mut chunks = Vec::new();
    let mut buf = String::new();

    for ch in raw.chars() {
        let normalized = if ch == '\n' || ch == '\r' || ch == '\t' { ' ' } else { ch };
        buf.push(normalized);
        if matches!(normalized, '.' | '!' | '?' | ',' | ';' | ':') {
            let trimmed = buf.split_whitespace().collect::<Vec<_>>().join(" ");
            if !trimmed.is_empty() {
                let pause_ms = if matches!(normalized, '.' | '!' | '?') {
                    220
                } else {
                    110
                };
                chunks.push(SpeechChunk {
                    text: trimmed,
                    pause_ms,
                });
            }
            buf.clear();
        }
    }

    let tail = buf.split_whitespace().collect::<Vec<_>>().join(" ");
    if !tail.is_empty() {
        chunks.push(SpeechChunk {
            text: tail,
            pause_ms: 0,
        });
    }
    chunks
}

fn cancel_native_speech(session_counter: &Rc<Cell<u64>>) {
    session_counter.set(session_counter.get().wrapping_add(1));
    if let Some(win) = web_sys::window() {
        if let Ok(synth) = win.speech_synthesis() {
            let _ = synth.cancel();
        }
    }
}

#[component]
pub fn ReaderView(book_id: Uuid, #[props(default = false)] is_embed: bool) -> Element {
    let mut active_page = use_signal(|| 0_u16);
    let mut total_pages = use_signal(|| 1_u16);
    let mut extracted_text = use_signal(String::new);
    let mut is_speaking = use_signal(|| false);
    let mut tts_rate = use_signal(|| 1.0_f32);
    let mut tts_pitch = use_signal(|| 1.0_f32);
    let mut tts_volume = use_signal(|| 1.0_f32);
    let mut show_tts_settings = use_signal(|| false);
    let mut show_stt_panel = use_signal(|| false);
    let mut status_message = use_signal(|| "Menyiapkan pembaca...".to_string());
    let mut is_rendering = use_signal(|| true);
    let mut use_canvas_pdfium = use_signal(|| false);

    // Token sesi TTS native untuk membatalkan antrean kalimat saat Stop, ganti halaman, atau unmount
    let tts_session_id = use_hook(|| Rc::new(Cell::new(0_u64)));
    let tts_session_drop = tts_session_id.clone();
    use_drop(move || {
        cancel_native_speech(&tts_session_drop);
    });

    // Unduh metadata & byte PDF SEKALI saja dan simpan di memori (RAM 2GB friendly)
    let book_res = use_resource(move || async move {
        Request::get(&format!("/api/books/digital/{}", book_id))
            .send()
            .await
            .ok()?
            .json::<DigitalBook>()
            .await
            .ok()
    });

    let pdf_bytes_res = use_resource(move || {
        let maybe_book = book_res.read().as_ref().and_then(|b| b.clone());
        async move {
            let book = maybe_book?;
            if book.pdf_url.trim().is_empty() {
                return None;
            }
            let resp = Request::get(&book.pdf_url).send().await.ok()?;
            if !resp.ok() {
                return None;
            }
            resp.binary().await.ok()
        }
    });

    // Render halaman aktif dari cache byte PDF di memori atau fallback pembaca bawaan
    use_effect(move || {
        let page_index = active_page();
        let book_state = book_res.read().clone();
        let bytes_state = pdf_bytes_res.read().clone();

        let book = match book_state {
            Some(Some(b)) => b,
            Some(None) => {
                status_message.set("Buku tidak ditemukan.".to_string());
                is_rendering.set(false);
                return;
            }
            None => return,
        };

        #[cfg(target_arch = "wasm32")]
        let has_pdfium_module = web_sys::window()
            .and_then(|win| {
                js_sys::Reflect::get(&win, &wasm_bindgen::JsValue::from_str("PDFiumModule")).ok()
            })
            .map(|v| !v.is_undefined() && !v.is_null())
            .unwrap_or(false);

        #[cfg(not(target_arch = "wasm32"))]
        let has_pdfium_module = false;

        if !has_pdfium_module {
            if *use_canvas_pdfium.peek() {
                use_canvas_pdfium.set(false);
            }
            let fallback_text = format!(
                "{}. Ditulis oleh {}. {}",
                book.title, book.author, book.synopsis
            );
            if *extracted_text.peek() != fallback_text {
                extracted_text.set(fallback_text);
            }
            let book_pages = (book.total_pages.max(1) as u16).max(1);
            if *total_pages.peek() != book_pages {
                total_pages.set(book_pages);
            }
            status_message.set("Siap dibaca".to_string());
            is_rendering.set(false);
            return;
        }

        match bytes_state {
            None => {
                is_rendering.set(true);
            }
            Some(None) => {
                use_canvas_pdfium.set(false);
                let fallback_text = format!(
                    "{}. Ditulis oleh {}. {}",
                    book.title, book.author, book.synopsis
                );
                if *extracted_text.peek() != fallback_text {
                    extracted_text.set(fallback_text);
                }
                status_message.set("Menampilkan ringkasan bacaan".to_string());
                is_rendering.set(false);
            }
            Some(Some(bytes)) => {
                use_canvas_pdfium.set(true);
                is_rendering.set(true);

                #[cfg(target_arch = "wasm32")]
                let pdfium = Pdfium::default();

                #[cfg(not(target_arch = "wasm32"))]
                let pdfium = {
                    let Ok(bindings) = Pdfium::bind_to_system_library() else {
                        use_canvas_pdfium.set(false);
                        is_rendering.set(false);
                        return;
                    };
                    Pdfium::new(bindings)
                };

                if let Ok(document) = pdfium.load_pdf_from_byte_slice(&bytes, None) {
                    let count = document.pages().len().max(1);
                    if *total_pages.peek() != count {
                        total_pages.set(count);
                    }
                    let clamped_index = page_index.min(count.saturating_sub(1));
                    if let Ok(page) = document.pages().get(clamped_index) {
                        let text = page.text().map(|t| t.all()).unwrap_or_default();
                        extracted_text.set(text);

                        let config = PdfRenderConfig::new()
                            .set_target_width(1200)
                            .set_maximum_height(1600);
                        if let Ok(bitmap) = page.render_with_config(&config) {
                            let width = bitmap.width() as u32;
                            let height = bitmap.height() as u32;
                            let rgba = bitmap.as_rgba_bytes();
                            if let Some(window) = web_sys::window() {
                                if let Some(doc) = window.document() {
                                    if let Some(el) = doc.get_element_by_id("pdfium-canvas") {
                                        if let Ok(canvas) = el.dyn_into::<HtmlCanvasElement>() {
                                            canvas.set_width(width);
                                            canvas.set_height(height);
                                            if let Ok(Some(ctx_obj)) = canvas.get_context("2d") {
                                                if let Ok(ctx) =
                                                    ctx_obj.dyn_into::<CanvasRenderingContext2d>()
                                                {
                                                    if let Ok(img) =
                                                        ImageData::new_with_u8_clamped_array_and_sh(
                                                            Clamped(rgba.as_slice()),
                                                            width,
                                                            height,
                                                        )
                                                    {
                                                        let _ = ctx.put_image_data(&img, 0, 0);
                                                        status_message
                                                            .set("Halaman siap dibaca".to_string());
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                } else {
                    status_message.set("Dokumen PDF tidak dapat didekode.".to_string());
                }
                is_rendering.set(false);
            }
        }
    });

    // Gesture Swipe Mobile (web-sys touchstart & touchend pada area <canvas>, threshold > 50px)
    let touch_listeners: Rc<
        RefCell<
            Option<(
                EventTarget,
                Closure<dyn FnMut(TouchEvent)>,
                Closure<dyn FnMut(TouchEvent)>,
            )>,
        >,
    > = use_hook(|| Rc::new(RefCell::new(None)));

    let touch_listeners_setup = touch_listeners.clone();
    use_effect(move || {
        if touch_listeners_setup.borrow().is_some() {
            return;
        }
        if let Some(window) = web_sys::window() {
            if let Some(doc) = window.document() {
                if let Some(el) = doc.get_element_by_id("pdfium-canvas") {
                    if let Ok(target) = el.dyn_into::<EventTarget>() {
                        let touch_start_x = Rc::new(Cell::new(None::<f64>));
                        let start_x_capture = touch_start_x.clone();

                        let on_touch_start = Closure::<dyn FnMut(TouchEvent)>::new(
                            move |evt: TouchEvent| {
                                if let Some(touch) = evt.touches().get(0) {
                                    start_x_capture.set(Some(touch.client_x() as f64));
                                }
                            },
                        );

                        let on_touch_end = Closure::<dyn FnMut(TouchEvent)>::new(
                            move |evt: TouchEvent| {
                                if let Some(start_x) = touch_start_x.take() {
                                    if let Some(touch) = evt.changed_touches().get(0) {
                                        let delta_x = (touch.client_x() as f64) - start_x;
                                        if delta_x < -50.0 {
                                            let curr = *active_page.peek();
                                            let max_page = *total_pages.peek();
                                            if curr + 1 < max_page {
                                                active_page.set(curr + 1);
                                            }
                                        } else if delta_x > 50.0 {
                                            let curr = *active_page.peek();
                                            active_page.set(curr.saturating_sub(1));
                                        }
                                    }
                                }
                            },
                        );

                        let _ = target.add_event_listener_with_callback(
                            "touchstart",
                            on_touch_start.as_ref().unchecked_ref(),
                        );
                        let _ = target.add_event_listener_with_callback(
                            "touchend",
                            on_touch_end.as_ref().unchecked_ref(),
                        );

                        *touch_listeners_setup.borrow_mut() =
                            Some((target, on_touch_start, on_touch_end));
                    }
                }
            }
        }
    });

    let touch_listeners_drop = touch_listeners.clone();
    use_drop(move || {
        if let Some((target, on_start, on_end)) = touch_listeners_drop.borrow_mut().take() {
            let _ = target.remove_event_listener_with_callback(
                "touchstart",
                on_start.as_ref().unchecked_ref(),
            );
            let _ = target.remove_event_listener_with_callback(
                "touchend",
                on_end.as_ref().unchecked_ref(),
            );
        }
    });

    let tts_for_click = tts_session_id.clone();
    let trigger_tts = move |_| {
        if is_speaking() {
            cancel_native_speech(&tts_for_click);
            is_speaking.set(false);
            return;
        }

        let text = extracted_text();
        let chunks = split_sentences_with_pauses(&text);
        if chunks.is_empty() {
            return;
        }

        cancel_native_speech(&tts_for_click);
        let active_session = tts_for_click.get();
        let session_ref = tts_for_click.clone();
        let rate = tts_rate();
        let pitch = tts_pitch();
        let volume = tts_volume();
        is_speaking.set(true);

        spawn_local(async move {
            let Some(win) = web_sys::window() else {
                is_speaking.set(false);
                return;
            };
            let Ok(synth) = win.speech_synthesis() else {
                is_speaking.set(false);
                return;
            };

            for chunk in chunks {
                if session_ref.get() != active_session {
                    return;
                }
                let Ok(utterance) = SpeechSynthesisUtterance::new_with_text(&chunk.text) else {
                    break;
                };
                utterance.set_lang("id-ID");
                utterance.set_rate(rate);
                utterance.set_pitch(pitch);
                utterance.set_volume(volume);

                let finished = Rc::new(Cell::new(false));
                let finished_end = finished.clone();
                let on_end = Closure::<dyn FnMut()>::new(move || {
                    finished_end.set(true);
                });
                let finished_err = finished.clone();
                let on_err = Closure::<dyn FnMut()>::new(move || {
                    finished_err.set(true);
                });
                utterance.set_onend(Some(on_end.as_ref().unchecked_ref()));
                utterance.set_onerror(Some(on_err.as_ref().unchecked_ref()));

                synth.speak(&utterance);

                while !finished.get() {
                    if session_ref.get() != active_session {
                        utterance.set_onend(None);
                        utterance.set_onerror(None);
                        return;
                    }
                    TimeoutFuture::new(40).await;
                }
                utterance.set_onend(None);
                utterance.set_onerror(None);

                if chunk.pause_ms > 0 {
                    TimeoutFuture::new(chunk.pause_ms).await;
                }
            }

            if session_ref.get() == active_session {
                is_speaking.set(false);
            }
        });
    };

    let tts_for_prev = tts_session_id.clone();
    let go_prev = move || {
        if is_speaking() {
            cancel_native_speech(&tts_for_prev);
            is_speaking.set(false);
        }
        active_page.set(active_page().saturating_sub(1));
    };

    let tts_for_next = tts_session_id.clone();
    let go_next = move || {
        if is_speaking() {
            cancel_native_speech(&tts_for_next);
            is_speaking.set(false);
        }
        let curr = active_page();
        if curr + 1 < total_pages() {
            active_page.set(curr + 1);
        }
    };

    let mut go_prev_kb = go_prev.clone();
    let mut go_next_kb = go_next.clone();
    let mut go_prev_edge = go_prev.clone();
    let mut go_next_edge = go_next.clone();
    let mut go_prev_fab = go_prev.clone();
    let mut go_next_fab = go_next.clone();

    let book_title = book_res
        .read()
        .as_ref()
        .and_then(|b| b.as_ref())
        .map(|b| b.title.clone())
        .unwrap_or_else(|| "Memuat Dokumen...".to_string());

    rsx! {
        div {
            class: "w-[100vw] h-[100dvh] overflow-y-auto overflow-x-hidden bg-[#181512] text-stone-100 flex flex-col justify-between relative select-none focus:outline-none",
            "data-testid": if is_embed { "lms-embed-reader" } else { "standalone-reader" },
            tabindex: "0",
            onkeydown: move |evt| {
                match evt.key() {
                    Key::ArrowLeft => {
                        evt.prevent_default();
                        go_prev_kb();
                    }
                    Key::ArrowRight => {
                        evt.prevent_default();
                        go_next_kb();
                    }
                    _ => {}
                }
            },

            // Top Overlay Bar: Hanya tampil pada mode mandiri (is_embed == false)
            if !is_embed {
                div { class: "fixed top-0 inset-x-0 z-30 p-3 sm:p-5 flex items-center justify-between pointer-events-none",
                    Link {
                        to: Route::Bookshelf {},
                        class: "pointer-events-auto inline-flex items-center gap-2 px-4 py-2 rounded-full bg-stone-900/80 hover:bg-stone-800 text-xs font-semibold text-white backdrop-blur-md border border-white/15 shadow-lg transition-all cursor-pointer min-h-[44px]",
                        svg {
                            class: "w-4 h-4",
                            fill: "none",
                            stroke: "currentColor",
                            stroke_width: "2",
                            view_box: "0 0 24 24",
                            path { d: "M10 19l-7-7m0 0l7-7m-7 7h18" }
                        }
                        span { "Kembali ke Pustaka" }
                    }

                    div { class: "pointer-events-auto hidden sm:flex items-center gap-3 px-4 py-2 rounded-full bg-stone-900/80 backdrop-blur-md border border-white/15 shadow-lg text-xs font-medium text-stone-200 truncate max-w-sm lg:max-w-md min-h-[44px]",
                        span { class: "truncate font-semibold text-white", "{book_title}" }
                    }
                }
            }

            // Desktop Left Edge Quick-Turn Button
            button {
                r#type: "button",
                aria_label: "Halaman Sebelumnya",
                disabled: active_page() == 0,
                onclick: move |_| go_prev_edge(),
                class: "fixed left-3 top-1/2 -translate-y-1/2 z-30 min-w-[44px] min-h-[44px] hidden lg:flex items-center justify-center rounded-full bg-stone-950/60 hover:bg-stone-900 text-white backdrop-blur-md border border-white/10 opacity-30 hover:opacity-100 disabled:opacity-0 disabled:pointer-events-none transition-all cursor-pointer shadow-xl",
                svg { class: "w-5 h-5", fill: "none", stroke: "currentColor", stroke_width: "2.5", view_box: "0 0 24 24",
                    path { d: "M15 19l-7-7 7-7" }
                }
            }

            // Desktop Right Edge Quick-Turn Button
            button {
                r#type: "button",
                aria_label: "Halaman Berikutnya",
                disabled: active_page() + 1 >= total_pages(),
                onclick: move |_| go_next_edge(),
                class: "fixed right-3 top-1/2 -translate-y-1/2 z-30 min-w-[44px] min-h-[44px] hidden lg:flex items-center justify-center rounded-full bg-stone-950/60 hover:bg-stone-900 text-white backdrop-blur-md border border-white/10 opacity-30 hover:opacity-100 disabled:opacity-0 disabled:pointer-events-none transition-all cursor-pointer shadow-xl",
                svg { class: "w-5 h-5", fill: "none", stroke: "currentColor", stroke_width: "2.5", view_box: "0 0 24 24",
                    path { d: "M9 5l7 7-7 7" }
                }
            }

            // Main Stretch Full-Width Viewport Area: Pdfium Canvas atau Pembaca Bawaan Browser
            main {
                class: if is_embed {
                    "flex-1 w-full min-h-full flex items-start lg:items-center justify-center px-0 sm:px-1 lg:px-3 pt-0 lg:pt-3 pb-24 lg:pb-3 relative"
                } else {
                    "flex-1 w-full min-h-full flex items-start lg:items-center justify-center px-3 sm:px-6 pt-16 lg:pt-16 pb-24 relative"
                },
                if use_canvas_pdfium() {
                    canvas {
                        id: "pdfium-canvas",
                        class: "w-full h-auto object-fill lg:w-auto lg:max-w-full lg:max-h-full bg-stone-800 shadow-2xl cursor-grab active:cursor-grabbing",
                        width: "1200",
                        height: "1600",
                    }
                } else if let Some(Some(book)) = &*book_res.read() {
                    if !book.pdf_url.trim().is_empty() {
                        div { class: "w-full max-w-5xl space-y-3",
                            iframe {
                                src: "{book.pdf_url}",
                                title: "{book.title}",
                                class: "w-full h-[76dvh] rounded-2xl bg-white shadow-2xl border border-white/15",
                            }
                            div { class: "flex flex-wrap items-center justify-between gap-2 px-4 py-2.5 rounded-xl bg-stone-900/80 border border-white/10 text-xs text-stone-300",
                                span { "{book.title} — {book.author}" }
                                a {
                                    href: "{book.pdf_url}",
                                    target: "_blank",
                                    rel: "noopener noreferrer",
                                    class: "font-semibold text-amber-300 hover:text-amber-200 underline",
                                    "Buka PDF di Tab Baru"
                                }
                            }
                        }
                    } else {
                        article { class: "w-full max-w-2xl bg-[#FAF5E8] text-stone-900 rounded-2xl shadow-2xl border border-amber-200/40 p-6 sm:p-10 space-y-5",
                            div { class: "flex items-center justify-between text-xs font-mono text-[#8C4A19] border-b border-stone-300/70 pb-3",
                                span { class: "font-semibold uppercase", "{book.genre}" }
                                span { "{book.published_year} • {book.total_pages} hlm" }
                            }
                            div { class: "space-y-1.5",
                                h1 { class: "font-serif text-2xl sm:text-3xl font-bold text-stone-900", "{book.title}" }
                                p { class: "text-sm font-medium text-stone-600", "Oleh {book.author}" }
                            }
                            p { class: "text-sm leading-relaxed text-stone-800 whitespace-pre-line",
                                if book.synopsis.trim().is_empty() {
                                    "Belum ada sinopsis atau berkas PDF yang ditautkan pada buku ini."
                                } else {
                                    "{book.synopsis}"
                                }
                            }
                        }
                    }
                }

                if is_rendering() {
                    div { class: "fixed inset-0 flex items-center justify-center bg-black/40 backdrop-blur-xs z-20 pointer-events-none",
                        div { class: "px-4 py-2 rounded-full bg-stone-900/90 text-xs font-medium text-amber-200 border border-amber-300/20 flex items-center gap-2",
                            span { "{status_message}" }
                        }
                    }
                }
            }

            // Floating Action Controls Dock (FAB Overlay)
            div { class: "fixed bottom-4 sm:bottom-6 inset-x-0 mx-auto w-[94vw] max-w-xl z-40 flex flex-col items-center pointer-events-auto",
                if show_stt_panel() {
                    div { class: "w-full",
                        ReadingAssessment {
                            reference_text: extracted_text(),
                            lang: "id-ID".to_string(),
                            on_close: move |_| show_stt_panel.set(false),
                        }
                    }
                }

                if show_tts_settings() {
                    div { class: "w-full mb-2.5 bg-stone-950/95 backdrop-blur-md border border-white/15 rounded-2xl p-3.5 text-xs grid grid-cols-1 sm:grid-cols-3 gap-3 shadow-2xl",
                        label { class: "flex flex-col gap-1",
                            span { class: "text-stone-300", "Rate: {tts_rate():.1}x" }
                            input {
                                r#type: "range",
                                min: "0.7",
                                max: "1.5",
                                step: "0.1",
                                value: "{tts_rate()}",
                                oninput: move |evt| {
                                    if let Ok(v) = evt.value().parse::<f32>() {
                                        tts_rate.set(v);
                                    }
                                },
                            }
                        }
                        label { class: "flex flex-col gap-1",
                            span { class: "text-stone-300", "Pitch: {tts_pitch():.1}" }
                            input {
                                r#type: "range",
                                min: "0.7",
                                max: "1.4",
                                step: "0.1",
                                value: "{tts_pitch()}",
                                oninput: move |evt| {
                                    if let Ok(v) = evt.value().parse::<f32>() {
                                        tts_pitch.set(v);
                                    }
                                },
                            }
                        }
                        label { class: "flex flex-col gap-1",
                            span { class: "text-stone-300", "Volume: {(tts_volume() * 100.0).round()}%" }
                            input {
                                r#type: "range",
                                min: "0.2",
                                max: "1.0",
                                step: "0.1",
                                value: "{tts_volume()}",
                                oninput: move |evt| {
                                    if let Ok(v) = evt.value().parse::<f32>() {
                                        tts_volume.set(v);
                                    }
                                },
                            }
                        }
                    }
                }

                div { class: "w-fit flex items-center gap-2 sm:gap-3 p-1.5 rounded-full bg-stone-950/85 backdrop-blur-md border border-white/15 shadow-2xl opacity-80 hover:opacity-100 focus-within:opacity-100 transition-opacity duration-300",
                    button {
                        r#type: "button",
                        aria_label: "Halaman Sebelumnya",
                        disabled: active_page() == 0,
                        onclick: move |_| go_prev_fab(),
                        class: "min-w-[44px] min-h-[44px] p-2.5 rounded-full bg-stone-900 hover:bg-stone-800 disabled:opacity-30 disabled:cursor-not-allowed text-white flex items-center justify-center transition-colors cursor-pointer",
                        svg { class: "w-4 h-4", fill: "none", stroke: "currentColor", stroke_width: "2", view_box: "0 0 24 24",
                            path { d: "M15 19l-7-7 7-7" }
                        }
                    }

                    div { class: "px-3 py-1.5 text-xs font-mono tabular-nums text-stone-300 whitespace-nowrap",
                        "{active_page() + 1} / {total_pages()}"
                    }

                    button {
                        r#type: "button",
                        aria_label: "Halaman Berikutnya",
                        disabled: active_page() + 1 >= total_pages(),
                        onclick: move |_| go_next_fab(),
                        class: "min-w-[44px] min-h-[44px] p-2.5 rounded-full bg-stone-900 hover:bg-stone-800 disabled:opacity-30 disabled:cursor-not-allowed text-white flex items-center justify-center transition-colors cursor-pointer",
                        svg { class: "w-4 h-4", fill: "none", stroke: "currentColor", stroke_width: "2", view_box: "0 0 24 24",
                            path { d: "M9 5l7 7-7 7" }
                        }
                    }

                    div { class: "h-5 w-px bg-white/20 mx-0.5" }

                    button {
                        r#type: "button",
                        aria_label: "Pengaturan TTS",
                        onclick: move |_| show_tts_settings.set(!show_tts_settings()),
                        class: "min-w-[44px] min-h-[44px] p-2.5 rounded-full bg-stone-900 hover:bg-stone-800 text-stone-200 flex items-center justify-center cursor-pointer text-xs font-semibold",
                        "Rate"
                    }

                    button {
                        r#type: "button",
                        aria_label: if is_speaking() { "Hentikan Suara TTS" } else { "Bacakan Teks Halaman (TTS)" },
                        onclick: trigger_tts,
                        class: format!(
                            "min-w-[44px] min-h-[44px] px-3.5 py-2 rounded-full text-xs font-semibold flex items-center gap-2 transition-colors cursor-pointer shadow-xs {}",
                            if is_speaking() { "bg-rose-600 hover:bg-rose-500 text-white" } else { "bg-teal-700 hover:bg-teal-600 text-white" }
                        ),
                        span { if is_speaking() { "Stop TTS" } else { "TTS" } }
                    }

                    button {
                        r#type: "button",
                        aria_label: "Uji Kelancaran Baca STT",
                        onclick: move |_| show_stt_panel.set(!show_stt_panel()),
                        class: format!(
                            "min-w-[44px] min-h-[44px] px-3.5 py-2 rounded-full text-xs font-semibold flex items-center gap-2 transition-colors cursor-pointer {}",
                            if show_stt_panel() { "bg-emerald-500 text-stone-950" } else { "bg-stone-800 hover:bg-stone-700 text-white" }
                        ),
                        "STT"
                    }
                }
            }
        }
    }
}

#[component]
pub fn PdfViewerPage(book_id: Uuid) -> Element {
    rsx! {
        ReaderView { book_id, is_embed: false }
    }
}
