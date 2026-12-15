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
use wasm_bindgen::{Clamped, JsCast, JsValue};
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{
    CanvasRenderingContext2d, EventTarget, HtmlCanvasElement, ImageData, SpeechSynthesis,
    SpeechSynthesisUtterance, SpeechSynthesisVoice, TouchEvent,
};

// Simpan instance Pdfium tunggal di thread-local agar tidak pernah di-drop/rebind antar render
// (pdfium-render menyimpan bindings di OnceCell global; rebind ulang memicu error/panic).
thread_local! {
    static PDFIUM_SINGLETON: RefCell<Option<Pdfium>> = const { RefCell::new(None) };
}

type ActiveTtsHolder =
    Rc<RefCell<Option<(SpeechSynthesisUtterance, Closure<dyn FnMut()>, Closure<dyn FnMut()>)>>>;

fn stop_tts_sync(synth_opt: &Option<SpeechSynthesis>, holder: &ActiveTtsHolder) {
    if let Some((utterance, _end_cb, _err_cb)) = holder.borrow_mut().take() {
        utterance.set_onend(None);
        utterance.set_onerror(None);
    }
    if let Some(synth) = synth_opt {
        let _ = synth.cancel();
    }
}

fn find_indonesian_voice(synth: &SpeechSynthesis) -> Option<SpeechSynthesisVoice> {
    let voices = synth.get_voices();
    let len = voices.length();
    for i in 0..len {
        let val = voices.get(i);
        if let Ok(voice) = val.dyn_into::<SpeechSynthesisVoice>() {
            if voice.lang().to_lowercase().starts_with("id") {
                return Some(voice);
            }
        }
    }
    None
}

#[cfg(target_arch = "wasm32")]
async fn probe_single_asset(path: &str) -> String {
    match Request::get(path).send().await {
        Ok(resp) => {
            let ct = resp
                .headers()
                .get("content-type")
                .unwrap_or_else(|| "-".to_string());
            format!("{}: HTTP {} ({})", path, resp.status(), ct)
        }
        Err(err) => format!("{}: gagal jaringan ({:?})", path, err),
    }
}

#[cfg(target_arch = "wasm32")]
async fn probe_pdfium_http_status() -> String {
    let js_status = probe_single_asset("/pdfium.js").await;
    let wasm_status = probe_single_asset("/pdfium.wasm").await;
    format!("{} | {}", js_status, wasm_status)
}

#[cfg(target_arch = "wasm32")]
async fn bind_pdfium_wasm_once() -> Result<(), String> {
    if PDFIUM_SINGLETON.with(|cell| cell.borrow().is_some()) {
        return Ok(());
    }

    let Some(win) = web_sys::window() else {
        return Err("Window browser tidak tersedia.".to_string());
    };

    // Tunggu window.__pdfiumReady tersedia (jika script dari app.rs/index.html baru disisipkan)
    let mut ready_promise_opt: Option<js_sys::Promise> = None;
    for _ in 0..80 {
        if let Ok(val) = js_sys::Reflect::get(&win, &JsValue::from_str("__pdfiumReady")) {
            if let Ok(p) = val.dyn_into::<js_sys::Promise>() {
                ready_promise_opt = Some(p);
                break;
            }
        }
        TimeoutFuture::new(50).await;
    }

    let Some(ready_promise) = ready_promise_opt else {
        let http_info = probe_pdfium_http_status().await;
        return Err(format!(
            "Loader window.__pdfiumReady tidak ditemukan — {}",
            http_info
        ));
    };

    if let Err(err) = JsFuture::from(ready_promise).await {
        let http_info = probe_pdfium_http_status().await;
        let detail = err
            .as_string()
            .or_else(|| {
                js_sys::Reflect::get(&err, &JsValue::from_str("message"))
                    .ok()
                    .and_then(|v| v.as_string())
            })
            .unwrap_or_else(|| format!("{:?}", err));
        return Err(format!(
            "PDFium WASM gagal diinisialisasi ({}) — {}",
            detail, http_info
        ));
    }

    let runtime_ready = js_sys::Reflect::get(&win, &JsValue::from_str("__pdfiumRuntimeReady"))
        .ok()
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    if !runtime_ready {
        let http_info = probe_pdfium_http_status().await;
        return Err(format!(
            "Runtime PDFium Emscripten belum siap — {}",
            http_info
        ));
    }

    // Ekspos wasm_bindgen::exports() ke window agar JS wrapper `initialize_pdfium_render` dapat mengikat callback
    let local_exports = wasm_bindgen::exports();
    let _ = js_sys::Reflect::set(
        &win,
        &JsValue::from_str("__pustakaWasmExports"),
        &local_exports,
    );

    // Temukan modul JS wasm-bindgen Dioxus secara dinamis (baik /assets/frontend-*.js maupun /wasm/frontend.js)
    let js_fn = js_sys::Function::new_no_args(
        r#"return (async () => {
            const pdfiumMod = window.PDFiumModuleInstance || window.Module;
            if (!pdfiumMod) {
                return 'ERR:Objek Module/PDFiumModuleInstance kosong setelah __pdfiumReady';
            }
            const candidates = new Set();
            for (const el of document.querySelectorAll('link[rel="modulepreload"][href], script[src]')) {
                const href = el.getAttribute('href') || el.getAttribute('src') || '';
                if (href && href.includes('.js') && !href.endsWith('/pdfium.js')) {
                    candidates.add(href);
                }
            }
            for (const sc of document.querySelectorAll('script[type="module"]')) {
                const txt = sc.textContent || '';
                for (const m of txt.matchAll(/(?:from\s+|import\s*\(\s*)["']([^"']+\.js(?:\?[^"']*)?)["']/g)) {
                    if (!m[1].endsWith('/pdfium.js')) candidates.add(m[1]);
                }
            }
            if (window.performance && typeof performance.getEntriesByType === 'function') {
                for (const entry of performance.getEntriesByType('resource')) {
                    if (entry.name && entry.name.includes('.js') && !entry.name.endsWith('/pdfium.js')) {
                        try {
                            const u = new URL(entry.name, window.location.href);
                            if (u.origin === window.location.origin) {
                                candidates.add(u.pathname + u.search);
                            }
                        } catch (_) {}
                    }
                }
            }
            candidates.add('/wasm/frontend.js');
            candidates.add('/assets/frontend.js');

            const errors = [];
            for (const url of candidates) {
                try {
                    const mod = await import(url);
                    if (typeof mod.initialize_pdfium_render === 'function') {
                        const ok = Boolean(mod.initialize_pdfium_render(pdfiumMod, window.__pustakaWasmExports, false));
                        return ok ? 'OK' : ('ERR:initialize_pdfium_render() mengembalikan false dari ' + url);
                    }
                } catch (e) {
                    errors.push(url + ': ' + (e && e.message ? e.message : String(e)));
                }
            }
            return 'ERR:initialize_pdfium_render tidak ditemukan. Dicoba [' + Array.from(candidates).join(', ') + '] -> ' + errors.join(' | ');
        })();"#,
    );

    let promise_val = js_fn
        .call0(&JsValue::NULL)
        .map_err(|_| "Gagal mengeksekusi pengikat modul PDFium.".to_string())?;
    let promise: js_sys::Promise = promise_val
        .dyn_into()
        .map_err(|_| "Pengikat modul PDFium tidak mengembalikan Promise valid.".to_string())?;
    let bind_result = JsFuture::from(promise)
        .await
        .map_err(|err| format!("Gagal mengikat modul PDFium ({:?})", err))?;

    let status_str = bind_result.as_string().unwrap_or_default();
    if status_str != "OK" {
        let http_info = probe_pdfium_http_status().await;
        return Err(format!("{} — {}", status_str, http_info));
    }

    match Pdfium::bind_to_system_library() {
        Ok(bindings) => {
            let instance = Pdfium::new(bindings);
            PDFIUM_SINGLETON.with(|cell| {
                *cell.borrow_mut() = Some(instance);
            });
            Ok(())
        }
        Err(e) => {
            let http_info = probe_pdfium_http_status().await;
            Err(format!(
                "Pdfium::bind_to_system_library() gagal ({e:?}) — {http_info}"
            ))
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn bind_pdfium_wasm_once() -> Result<(), String> {
    if PDFIUM_SINGLETON.with(|cell| cell.borrow().is_some()) {
        return Ok(());
    }
    match Pdfium::bind_to_system_library() {
        Ok(bindings) => {
            let instance = Pdfium::new(bindings);
            PDFIUM_SINGLETON.with(|cell| {
                *cell.borrow_mut() = Some(instance);
            });
            Ok(())
        }
        Err(err) => Err(format!("PDFium gagal diikat: {:?}", err)),
    }
}

fn apply_fallback(
    mut extracted_text: Signal<String>,
    mut total_pages: Signal<u16>,
    fallback: String,
    pages: u16,
) {
    if *extracted_text.peek() != fallback {
        extracted_text.set(fallback);
    }
    if *total_pages.peek() != pages {
        total_pages.set(pages);
    }
}

#[component]
pub fn ReaderView(book_id: Uuid, #[props(default = false)] is_embed: bool) -> Element {
    let mut active_page = use_signal(|| 0_u16);
    let mut total_pages = use_signal(|| 1_u16);
    let mut is_flipping = use_signal(|| false);
    let mut extracted_text = use_signal(String::new);
    let mut is_speaking = use_signal(|| false);
    let mut tts_voice_warning = use_signal(|| None::<String>);
    let mut tts_rate = use_signal(|| 1.0_f32);
    let mut tts_pitch = use_signal(|| 1.0_f32);
    let mut tts_volume = use_signal(|| 1.0_f32);
    let mut show_tts_settings = use_signal(|| false);
    let mut show_stt_panel = use_signal(|| false);
    let mut status_message = use_signal(|| "Menyiapkan pembaca...".to_string());
    let mut is_rendering = use_signal(|| true);
    let mut use_canvas_pdfium = use_signal(|| false);
    let mut canvas_mounted = use_signal(|| false);
    let mut show_debug_iframe = use_signal(|| false);

    // State inisialisasi Pdfium WASM sekali via use_hook
    let mut pdfium_ready = use_signal(|| None::<bool>);
    let mut pdfium_error = use_signal(|| None::<String>);

    use_hook(|| {
        if PDFIUM_SINGLETON.with(|cell| cell.borrow().is_some()) {
            pdfium_ready.set(Some(true));
            return;
        }
        spawn_local(async move {
            match bind_pdfium_wasm_once().await {
                Ok(()) => {
                    pdfium_error.set(None);
                    pdfium_ready.set(Some(true));
                }
                Err(err) => {
                    pdfium_error.set(Some(err.clone()));
                    status_message.set(err);
                    pdfium_ready.set(Some(false));
                }
            }
        });
    });

    // Simpan reference SpeechSynthesis & closure utterance aktif di use_hook agar tidak di-drop saat speak()
    let tts_synth: Rc<Option<SpeechSynthesis>> =
        use_hook(|| Rc::new(web_sys::window().and_then(|w| w.speech_synthesis().ok())));
    let active_tts: ActiveTtsHolder = use_hook(|| Rc::new(RefCell::new(None)));

    let tts_synth_drop = tts_synth.clone();
    let active_tts_drop = active_tts.clone();
    use_drop(move || {
        stop_tts_sync(&tts_synth_drop, &active_tts_drop);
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

    // Render halaman aktif dari singleton Pdfium atau fallback pembaca bawaan
    use_effect(move || {
        let page_index = active_page();
        let ready_state = pdfium_ready();
        let init_err = pdfium_error();
        let is_canvas_mounted = canvas_mounted();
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

        let fallback_text = format!(
            "{}. Ditulis oleh {}. {}",
            book.title, book.author, book.synopsis
        );
        let book_pages = (book.total_pages.max(1) as u16).max(1);

        if book.pdf_url.trim().is_empty() {
            if *use_canvas_pdfium.peek() {
                use_canvas_pdfium.set(false);
            }
            apply_fallback(extracted_text, total_pages, fallback_text.clone(), book_pages);
            status_message.set("Siap dibaca".to_string());
            is_rendering.set(false);
            return;
        }

        match ready_state {
            None => {
                status_message.set("Memuat mesin render PDFium WASM...".to_string());
                is_rendering.set(true);
                return;
            }
            Some(false) => {
                if *use_canvas_pdfium.peek() {
                    use_canvas_pdfium.set(false);
                }
                apply_fallback(extracted_text, total_pages, fallback_text.clone(), book_pages);
                status_message.set(
                    init_err.unwrap_or_else(|| {
                        "PDFium WASM gagal dimuat — cek /pdfium.wasm".to_string()
                    }),
                );
                is_rendering.set(false);
                return;
            }
            Some(true) => {}
        }

        match bytes_state {
            None => {
                status_message.set("Mengunduh berkas PDF...".to_string());
                is_rendering.set(true);
            }
            Some(None) => {
                use_canvas_pdfium.set(false);
                apply_fallback(extracted_text, total_pages, fallback_text.clone(), book_pages);
                status_message.set(
                    "PDF eksternal dibatasi CORS — menampilkan penampil bawaan browser.".to_string(),
                );
                is_rendering.set(false);
            }
            Some(Some(bytes)) => {
                if !*use_canvas_pdfium.peek() {
                    use_canvas_pdfium.set(true);
                }
                if !is_canvas_mounted {
                    is_rendering.set(true);
                    return;
                }
                is_rendering.set(true);

                PDFIUM_SINGLETON.with(|cell| {
                    let guard = cell.borrow();
                    let Some(pdfium) = guard.as_ref() else {
                        use_canvas_pdfium.set(false);
                        apply_fallback(extracted_text, total_pages, fallback_text.clone(), book_pages);
                        status_message.set(
                            "PDFium WASM belum terikat — cek /pdfium.wasm & /pdfium.js".to_string(),
                        );
                        is_rendering.set(false);
                        return;
                    };

                    let Some(canvas) = web_sys::window()
                        .and_then(|w| w.document())
                        .and_then(|d| d.get_element_by_id("pdfium-canvas"))
                        .and_then(|el| el.dyn_into::<HtmlCanvasElement>().ok())
                    else {
                        is_rendering.set(true);
                        return;
                    };

                    match pdfium.load_pdf_from_byte_slice(&bytes, None) {
                        Ok(document) => {
                            let count = document.pages().len().max(1);
                            if *total_pages.peek() != count {
                                total_pages.set(count);
                            }
                            let clamped_index = page_index.min(count.saturating_sub(1));
                            match document.pages().get(clamped_index) {
                                Ok(page) => {
                                    let text = page.text().map(|t| t.all()).unwrap_or_default();
                                    extracted_text.set(text);

                                    let config = PdfRenderConfig::new()
                                        .set_target_width(1200)
                                        .set_maximum_height(1600);
                                    match page.render_with_config(&config) {
                                        Ok(bitmap) => {
                                            let width = bitmap.width() as u32;
                                            let height = bitmap.height() as u32;
                                            let rgba = bitmap.as_rgba_bytes();
                                            canvas.set_width(width);
                                            canvas.set_height(height);
                                            if let Ok(Some(ctx_obj)) = canvas.get_context("2d") {
                                                if let Ok(ctx) = ctx_obj.dyn_into::<CanvasRenderingContext2d>() {
                                                    if let Ok(img) = ImageData::new_with_u8_clamped_array_and_sh(
                                                        Clamped(rgba.as_slice()),
                                                        width,
                                                        height,
                                                    ) {
                                                        let _ = ctx.put_image_data(&img, 0, 0);
                                                        status_message.set("Halaman siap dibaca".to_string());
                                                    }
                                                }
                                            }
                                        }
                                        Err(e) => {
                                            status_message.set(format!("Gagal merender halaman PDF: {:?}", e));
                                        }
                                    }
                                }
                                Err(e) => {
                                    status_message.set(format!("Halaman PDF tidak dapat dibuka: {:?}", e));
                                }
                            }
                        }
                        Err(e) => {
                            use_canvas_pdfium.set(false);
                            apply_fallback(extracted_text, total_pages, fallback_text.clone(), book_pages);
                            status_message.set(format!("Dokumen PDF tidak dapat didekode ({:?}).", e));
                        }
                    }
                    is_rendering.set(false);
                });
            }
        }
    });

    // Helper animasi flipbook CSS 3D (900ms total: 450ms putar, render halaman baru, 450ms kembali)
    let trigger_page_flip = {
        let synth_ref = tts_synth.clone();
        let holder_ref = active_tts.clone();
        move |target_page: u16| {
            if *is_flipping.peek() || target_page == *active_page.peek() {
                return;
            }
            if *is_speaking.peek() {
                stop_tts_sync(&synth_ref, &holder_ref);
                is_speaking.set(false);
            }
            is_flipping.set(true);
            spawn_local(async move {
                TimeoutFuture::new(450).await;
                active_page.set(target_page);
                TimeoutFuture::new(450).await;
                is_flipping.set(false);
            });
        }
    };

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
    let swipe_flip = trigger_page_flip.clone();
    use_effect(move || {
        let _ = use_canvas_pdfium();
        let _ = canvas_mounted();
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

                        let mut swipe_flip_inner = swipe_flip.clone();
                        let on_touch_end = Closure::<dyn FnMut(TouchEvent)>::new(
                            move |evt: TouchEvent| {
                                if let Some(start_x) = touch_start_x.take() {
                                    if let Some(touch) = evt.changed_touches().get(0) {
                                        let delta_x = (touch.client_x() as f64) - start_x;
                                        if delta_x < -50.0 {
                                            let curr = *active_page.peek();
                                            let max_page = *total_pages.peek();
                                            if curr + 1 < max_page {
                                                swipe_flip_inner(curr + 1);
                                            }
                                        } else if delta_x > 50.0 {
                                            let curr = *active_page.peek();
                                            if curr > 0 {
                                                swipe_flip_inner(curr.saturating_sub(1));
                                            }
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

    // TTS Sinkron (1 SpeechSynthesisUtterance untuk seluruh teks halaman, zero await sebelum speak())
    let tts_synth_click = tts_synth.clone();
    let active_tts_click = active_tts.clone();
    let trigger_tts = move |_| {
        if is_speaking() {
            stop_tts_sync(&tts_synth_click, &active_tts_click);
            is_speaking.set(false);
            return;
        }

        let full_text = extracted_text()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if full_text.is_empty() {
            tts_voice_warning.set(Some("Tidak ada teks yang dapat dibacakan pada halaman ini.".to_string()));
            return;
        }

        let Some(synth) = tts_synth_click.as_ref() else {
            tts_voice_warning.set(Some("Browser tidak mendukung Web Speech Synthesis (TTS).".to_string()));
            return;
        };

        let Ok(utterance) = SpeechSynthesisUtterance::new_with_text(&full_text) else {
            tts_voice_warning.set(Some("Gagal membuat objek suara TTS.".to_string()));
            return;
        };

        // Cek voice Indonesia secara non-blocking (jangan block speak() jika kosong)
        if let Some(id_voice) = find_indonesian_voice(synth) {
            tts_voice_warning.set(None);
            utterance.set_voice(Some(&id_voice));
        } else {
            tts_voice_warning.set(Some(
                "Voice ID tidak terdeteksi — memakai default browser".to_string(),
            ));
        }

        utterance.set_lang("id-ID");
        utterance.set_rate(tts_rate());
        utterance.set_pitch(tts_pitch());
        utterance.set_volume(tts_volume());

        let holder_on_end = active_tts_click.clone();
        let on_end = Closure::<dyn FnMut()>::new(move || {
            if let Some((u, _, _)) = holder_on_end.borrow_mut().take() {
                u.set_onend(None);
                u.set_onerror(None);
            }
            is_speaking.set(false);
        });

        let holder_on_err = active_tts_click.clone();
        let on_err = Closure::<dyn FnMut()>::new(move || {
            if let Some((u, _, _)) = holder_on_err.borrow_mut().take() {
                u.set_onend(None);
                u.set_onerror(None);
            }
            is_speaking.set(false);
        });

        utterance.set_onend(Some(on_end.as_ref().unchecked_ref()));
        utterance.set_onerror(Some(on_err.as_ref().unchecked_ref()));

        // Simpan utterance & Closure agar tetap hidup selama pembacaan berlangsung
        *active_tts_click.borrow_mut() = Some((utterance.clone(), on_end, on_err));
        is_speaking.set(true);

        // Panggil speak() secara SINKRON tanpa cancel() dan tanpa await agar user gesture tetap sah
        synth.speak(&utterance);
    };

    let mut flip_for_prev = trigger_page_flip.clone();
    let go_prev = move || {
        let curr = active_page();
        if curr > 0 {
            flip_for_prev(curr.saturating_sub(1));
        }
    };

    let mut flip_for_next = trigger_page_flip.clone();
    let go_next = move || {
        let curr = active_page();
        if curr + 1 < total_pages() {
            flip_for_next(curr + 1);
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
                disabled: active_page() == 0 || is_flipping(),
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
                disabled: active_page() + 1 >= total_pages() || is_flipping(),
                onclick: move |_| go_next_edge(),
                class: "fixed right-3 top-1/2 -translate-y-1/2 z-30 min-w-[44px] min-h-[44px] hidden lg:flex items-center justify-center rounded-full bg-stone-950/60 hover:bg-stone-900 text-white backdrop-blur-md border border-white/10 opacity-30 hover:opacity-100 disabled:opacity-0 disabled:pointer-events-none transition-all cursor-pointer shadow-xl",
                svg { class: "w-5 h-5", fill: "none", stroke: "currentColor", stroke_width: "2.5", view_box: "0 0 24 24",
                    path { d: "M9 5l7 7-7 7" }
                }
            }

            // Main Stretch Full-Width Viewport Area: Flipbook CSS 3D Pdfium Canvas atau Pembaca Bawaan Browser
            main {
                class: if is_embed {
                    "flex-1 w-full min-h-full flex flex-col items-center justify-center px-0 sm:px-1 lg:px-3 pt-0 lg:pt-3 pb-24 lg:pb-3 relative"
                } else {
                    "flex-1 w-full min-h-full flex flex-col items-center justify-center px-3 sm:px-6 pt-16 lg:pt-16 pb-24 relative"
                },
                if let Some(err) = pdfium_error() {
                    div { class: "mb-3 px-4 py-2 rounded-xl bg-amber-950/80 border border-amber-500/40 text-xs text-amber-200 max-w-2xl text-center",
                        "{err}"
                    }
                }

                if use_canvas_pdfium() {
                    div { class: "w-full flex justify-center [perspective:2000px]",
                        div {
                            class: format!(
                                "transition-transform duration-[900ms] ease-[cubic-bezier(0.25,1,0.5,1)] [transform-style:preserve-3d] [backface-visibility:hidden] {}",
                                if is_flipping() { "[transform:rotateY(-180deg)] opacity-90" } else { "[transform:rotateY(0deg)] opacity-100" }
                            ),
                            canvas {
                                id: "pdfium-canvas",
                                onmounted: move |_| canvas_mounted.set(true),
                                class: "w-full h-auto object-fill lg:w-auto lg:max-w-full lg:max-h-full bg-stone-800 shadow-2xl cursor-grab active:cursor-grabbing rounded-sm",
                                width: "1200",
                                height: "1600",
                            }
                        }
                    }
                } else if let Some(Some(book)) = &*book_res.read() {
                    if !book.pdf_url.trim().is_empty() {
                        div { class: "w-full max-w-4xl space-y-4",
                            div { class: "rounded-2xl bg-stone-900/90 border border-amber-500/40 p-6 sm:p-8 shadow-2xl space-y-4",
                                div { class: "space-y-1.5",
                                    h2 { class: "font-serif text-xl sm:text-2xl font-bold text-amber-200",
                                        "Mode Flipbook PDFium WASM Tidak Aktif"
                                    }
                                    p { class: "text-xs sm:text-sm text-stone-300 leading-relaxed",
                                        "{pdfium_error().unwrap_or_else(|| status_message())}"
                                    }
                                }
                                div { class: "flex flex-wrap items-center gap-3 pt-1",
                                    a {
                                        href: "{book.pdf_url}",
                                        target: "_blank",
                                        rel: "noopener noreferrer",
                                        class: "inline-flex items-center gap-2 px-4 py-2.5 rounded-xl bg-amber-600 hover:bg-amber-500 text-xs font-semibold text-white transition-colors cursor-pointer",
                                        "Buka PDF di Tab Baru"
                                    }
                                    button {
                                        r#type: "button",
                                        onclick: move |_| show_debug_iframe.set(!show_debug_iframe()),
                                        class: "inline-flex items-center gap-2 px-4 py-2.5 rounded-xl bg-stone-800 hover:bg-stone-700 border border-white/15 text-xs font-medium text-stone-200 transition-colors cursor-pointer",
                                        if show_debug_iframe() {
                                            "Sembunyikan Fallback Iframe (Mode Debug)"
                                        } else {
                                            "Tampilkan Fallback Iframe (Mode Debug)"
                                        }
                                    }
                                }
                            }
                            if show_debug_iframe() {
                                iframe {
                                    src: "{book.pdf_url}",
                                    title: "{book.title}",
                                    class: "w-full h-[72dvh] rounded-2xl bg-white shadow-2xl border border-white/15",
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
                if let Some(warn) = tts_voice_warning() {
                    div { class: "mb-2 px-3 py-1.5 rounded-full bg-amber-950/90 border border-amber-400/40 text-[11px] font-medium text-amber-200 shadow-lg",
                        "{warn}"
                    }
                }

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
                        disabled: active_page() == 0 || is_flipping(),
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
                        disabled: active_page() + 1 >= total_pages() || is_flipping(),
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
