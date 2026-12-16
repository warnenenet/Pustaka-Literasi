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

#[derive(Clone, PartialEq)]
enum PdfFetchState {
    WaitingBook,
    EmptyUrl,
    Ready(Vec<u8>),
    Failed,
}

struct RenderedPageInfo {
    text: String,
    total_pages: u16,
}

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

fn start_pdfium_bind(
    mut pdfium_ready: Signal<Option<bool>>,
    mut reader_error: Signal<Option<String>>,
    mut status_message: Signal<String>,
) {
    if PDFIUM_SINGLETON.with(|cell| cell.borrow().is_some()) {
        reader_error.set(None);
        pdfium_ready.set(Some(true));
        return;
    }
    spawn_local(async move {
        match bind_pdfium_wasm_once().await {
            Ok(()) => {
                reader_error.set(None);
                pdfium_ready.set(Some(true));
            }
            Err(_err) => {
                let short_msg = "PDFium WASM gagal dimuat — periksa /pdfium.wasm".to_string();
                reader_error.set(Some(short_msg.clone()));
                status_message.set(short_msg);
                pdfium_ready.set(Some(false));
            }
        }
    });
}

fn apply_metadata_text(
    mut extracted_text: Signal<String>,
    mut total_pages: Signal<u16>,
    text: String,
    pages: u16,
) {
    if *extracted_text.peek() != text {
        extracted_text.set(text);
    }
    if *total_pages.peek() != pages {
        total_pages.set(pages);
    }
}

fn render_pdf_page_to_canvas(
    bytes: &[u8],
    page_index: u16,
    canvas_id: &str,
) -> Result<RenderedPageInfo, String> {
    PDFIUM_SINGLETON.with(|cell| {
        let guard = cell.borrow();
        let pdfium = guard
            .as_ref()
            .ok_or_else(|| "Mesin PDFium WASM belum terikat.".to_string())?;

        let canvas = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id(canvas_id))
            .and_then(|el| el.dyn_into::<HtmlCanvasElement>().ok())
            .ok_or_else(|| "Elemen kanvas PDF tidak ditemukan.".to_string())?;

        let document = pdfium
            .load_pdf_from_byte_slice(bytes, None)
            .map_err(|_| "Berkas PDF tidak valid atau rusak.".to_string())?;

        let count = document.pages().len().max(1);
        if page_index >= count {
            return Err("Halaman di luar batas dokumen.".to_string());
        }

        let page = document
            .pages()
            .get(page_index)
            .map_err(|_| "Halaman PDF tidak dapat dibuka.".to_string())?;

        let text = page.text().map(|t| t.all()).unwrap_or_default();

        let viewport_w = web_sys::window()
            .and_then(|w| w.inner_width().ok())
            .and_then(|v| v.as_f64())
            .unwrap_or(720.0);
        let config = if viewport_w >= 900.0 {
            PdfRenderConfig::new()
                .set_target_width(1800)
                .set_maximum_height(2200)
        } else {
            PdfRenderConfig::new()
                .set_target_width(1440)
                .set_maximum_height(2200)
        };

        let bitmap = page
            .render_with_config(&config)
            .map_err(|_| "Gagal merender halaman PDF.".to_string())?;

        let width = bitmap.width() as u32;
        let height = bitmap.height() as u32;
        let rgba = bitmap.as_rgba_bytes();

        if canvas.width() != width {
            canvas.set_width(width);
        }
        if canvas.height() != height {
            canvas.set_height(height);
        }

        let ctx_obj = canvas
            .get_context("2d")
            .map_err(|_| "Konteks 2D kanvas tidak tersedia.".to_string())?
            .ok_or_else(|| "Konteks 2D kanvas kosong.".to_string())?;
        let ctx = ctx_obj
            .dyn_into::<CanvasRenderingContext2d>()
            .map_err(|_| "Gagal mengakses konteks 2D kanvas.".to_string())?;
        let img = ImageData::new_with_u8_clamped_array_and_sh(
            Clamped(rgba.as_slice()),
            width,
            height,
        )
        .map_err(|_| "Gagal membuat ImageData kanvas.".to_string())?;
        ctx.put_image_data(&img, 0, 0)
            .map_err(|_| "Gagal menulis piksel halaman ke kanvas.".to_string())?;

        Ok(RenderedPageInfo {
            text,
            total_pages: count,
        })
    })
}

fn copy_canvas_frame(src_id: &str, dst_id: &str) -> bool {
    let Some(doc) = web_sys::window().and_then(|w| w.document()) else {
        return false;
    };
    let Some(src) = doc
        .get_element_by_id(src_id)
        .and_then(|el| el.dyn_into::<HtmlCanvasElement>().ok())
    else {
        return false;
    };
    let Some(dst) = doc
        .get_element_by_id(dst_id)
        .and_then(|el| el.dyn_into::<HtmlCanvasElement>().ok())
    else {
        return false;
    };

    let w = src.width();
    let h = src.height();
    if w == 0 || h == 0 {
        return false;
    }
    if dst.width() != w {
        dst.set_width(w);
    }
    if dst.height() != h {
        dst.set_height(h);
    }
    if let Ok(Some(ctx_obj)) = dst.get_context("2d") {
        if let Ok(ctx) = ctx_obj.dyn_into::<CanvasRenderingContext2d>() {
            return ctx
                .draw_image_with_html_canvas_element(&src, 0.0, 0.0)
                .is_ok();
        }
    }
    false
}

#[component]
pub fn ReaderView(book_id: Uuid, #[props(default = false)] is_embed: bool) -> Element {
    let mut active_page = use_signal(|| 0_u16);
    let mut total_pages = use_signal(|| 1_u16);
    let mut is_flipping = use_signal(|| false);
    let mut flip_turning = use_signal(|| false);
    let mut flip_forward = use_signal(|| true);
    let mut curl_shadow_peak = use_signal(|| false);
    let mut flip_toast = use_signal(|| None::<String>);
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
    let mut has_rendered_once = use_signal(|| false);
    let mut canvas_mounted = use_signal(|| false);
    let mut reader_error = use_signal(|| None::<String>);
    let mut retry_nonce = use_signal(|| 0_u32);

    // State inisialisasi Pdfium WASM sekali via use_hook
    let mut pdfium_ready = use_signal(|| None::<bool>);

    use_hook(|| {
        start_pdfium_bind(pdfium_ready, reader_error, status_message);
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
    let book_res = use_resource(move || {
        let _ = retry_nonce();
        async move {
            Request::get(&format!("/api/books/digital/{}", book_id))
                .send()
                .await
                .ok()?
                .json::<DigitalBook>()
                .await
                .ok()
        }
    });

    let pdf_bytes_res = use_resource(move || {
        let _ = retry_nonce();
        let book_snapshot = book_res.read().clone();
        async move {
            let Some(maybe_book) = book_snapshot else {
                return PdfFetchState::WaitingBook;
            };
            let Some(book) = maybe_book else {
                return PdfFetchState::WaitingBook;
            };
            if book.pdf_url.trim().is_empty() {
                return PdfFetchState::EmptyUrl;
            }
            let Ok(resp) = Request::get(&book.pdf_url).send().await else {
                return PdfFetchState::Failed;
            };
            if !resp.ok() {
                return PdfFetchState::Failed;
            }
            match resp.binary().await {
                Ok(bytes) if !bytes.is_empty() => PdfFetchState::Ready(bytes),
                _ => PdfFetchState::Failed,
            }
        }
    });

    // Render halaman awal ke kanvas aktif (`page-turning` + salin ke `page-under` agar ukuran kotak sinkron).
    // Transisi antar halaman ditangani langsung oleh `trigger_page_flip` agar bebas kedipan.
    use_effect(move || {
        let _ = retry_nonce();
        let ready_state = pdfium_ready();
        let is_canvas_mounted = canvas_mounted();
        let book_state = book_res.read().clone();
        let bytes_state = pdf_bytes_res.read().clone();

        let book = match book_state {
            Some(Some(b)) => b,
            Some(None) => {
                reader_error.set(Some("Buku tidak ditemukan di katalog.".to_string()));
                status_message.set("Buku tidak ditemukan.".to_string());
                is_rendering.set(false);
                return;
            }
            None => {
                status_message.set("Memuat metadata buku...".to_string());
                is_rendering.set(true);
                return;
            }
        };

        let metadata_text = format!(
            "{}. Ditulis oleh {}. {}",
            book.title, book.author, book.synopsis
        );
        let book_pages = (book.total_pages.max(1) as u16).max(1);

        if book.pdf_url.trim().is_empty() {
            reader_error.set(None);
            apply_metadata_text(extracted_text, total_pages, metadata_text, book_pages);
            status_message.set("Siap dibaca".to_string());
            is_rendering.set(false);
            return;
        }

        match ready_state {
            None => {
                status_message.set("Memuat mesin PDFium WASM...".to_string());
                is_rendering.set(true);
                return;
            }
            Some(false) => {
                if reader_error.peek().is_none() {
                    reader_error.set(Some(
                        "PDFium WASM gagal dimuat — periksa /pdfium.wasm".to_string(),
                    ));
                }
                is_rendering.set(false);
                return;
            }
            Some(true) => {}
        }

        match bytes_state {
            None | Some(PdfFetchState::WaitingBook) => {
                status_message.set("Mengunduh berkas PDF...".to_string());
                is_rendering.set(true);
            }
            Some(PdfFetchState::EmptyUrl) => {
                reader_error.set(None);
                apply_metadata_text(extracted_text, total_pages, metadata_text, book_pages);
                is_rendering.set(false);
            }
            Some(PdfFetchState::Failed) => {
                reader_error.set(Some("Gagal mengunduh berkas PDF dari server.".to_string()));
                is_rendering.set(false);
            }
            Some(PdfFetchState::Ready(bytes)) => {
                if !is_canvas_mounted {
                    is_rendering.set(true);
                    return;
                }
                if *is_flipping.peek() {
                    return;
                }
                let page_index = *active_page.peek();
                match render_pdf_page_to_canvas(&bytes, page_index, "page-turning") {
                    Ok(info) => {
                        let _ = copy_canvas_frame("page-turning", "page-under");
                        let clamped = page_index.min(info.total_pages.saturating_sub(1));
                        if clamped != page_index {
                            active_page.set(clamped);
                        }
                        if *total_pages.peek() != info.total_pages {
                            total_pages.set(info.total_pages);
                        }
                        extracted_text.set(info.text);
                        reader_error.set(None);
                        has_rendered_once.set(true);
                        status_message.set("Halaman siap dibaca".to_string());
                    }
                    Err(err_msg) => {
                        reader_error.set(Some(err_msg));
                    }
                }
                is_rendering.set(false);
            }
        }
    });

    // Helper animasi flipbook dua lapis kanvas (Paper Page Turn 850ms)
    let trigger_page_flip = {
        let synth_ref = tts_synth.clone();
        let holder_ref = active_tts.clone();
        move |target_page: u16| {
            let current = *active_page.peek();
            let max_pages = *total_pages.peek();
            if *is_flipping.peek() || target_page == current || target_page >= max_pages {
                return;
            }

            if *is_speaking.peek() {
                stop_tts_sync(&synth_ref, &holder_ref);
                is_speaking.set(false);
            }

            flip_toast.set(None);
            is_flipping.set(true);
            flip_forward.set(target_page > current);
            flip_turning.set(false);
            curl_shadow_peak.set(false);

            // Langkah 1 & 2: Render halaman tujuan ke `page-under` lebih dulu sebelum animasi berjalan.
            let render_outcome = {
                let bytes_guard = pdf_bytes_res.peek();
                match &*bytes_guard {
                    Some(PdfFetchState::Ready(bytes)) => {
                        render_pdf_page_to_canvas(bytes, target_page, "page-under")
                    }
                    _ => Err("Dokumen PDF belum siap.".to_string()),
                }
            };

            let info = match render_outcome {
                Ok(info) => info,
                Err(_) => {
                    is_flipping.set(false);
                    flip_toast.set(Some("Halaman tidak dapat dirender".to_string()));
                    spawn_local(async move {
                        TimeoutFuture::new(3000).await;
                        if flip_toast.peek().as_deref() == Some("Halaman tidak dapat dirender") {
                            flip_toast.set(None);
                        }
                    });
                    return;
                }
            };

            // Langkah 3-6: Pastikan frame `page-under` & orientasi awal berkomit di DOM,
            // lalu putar `page-turning` 850ms, redupkan & kembalikan bayangan lengkung,
            // dan setelah selesai salin `page-under` ke `page-turning` baru update `active_page`.
            spawn_local(async move {
                TimeoutFuture::new(32).await;
                flip_turning.set(true);
                curl_shadow_peak.set(true);

                TimeoutFuture::new(425).await;
                curl_shadow_peak.set(false);

                TimeoutFuture::new(430).await;
                if !copy_canvas_frame("page-under", "page-turning") {
                    let bytes_guard = pdf_bytes_res.peek();
                    if let Some(PdfFetchState::Ready(bytes)) = &*bytes_guard {
                        let _ = render_pdf_page_to_canvas(bytes, target_page, "page-turning");
                    }
                }
                extracted_text.set(info.text);
                if *total_pages.peek() != info.total_pages {
                    total_pages.set(info.total_pages);
                }
                active_page.set(target_page);
                flip_turning.set(false);
                is_flipping.set(false);
            });
        }
    };

    // Gesture Swipe Mobile (web-sys touchstart & touchend pada `page-turning`, threshold > 50px)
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
        let _ = canvas_mounted();
        if touch_listeners_setup.borrow().is_some() {
            return;
        }
        if let Some(window) = web_sys::window() {
            if let Some(doc) = window.document() {
                if let Some(el) = doc.get_element_by_id("page-turning") {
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
            tts_voice_warning.set(Some(
                "Tidak ada teks yang dapat dibacakan pada halaman ini.".to_string(),
            ));
            return;
        }

        let Some(synth) = tts_synth_click.as_ref() else {
            tts_voice_warning.set(Some(
                "Browser tidak mendukung Web Speech Synthesis (TTS).".to_string(),
            ));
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
    let mut go_prev_dock = go_prev.clone();
    let mut go_next_dock = go_next.clone();

    let book_opt = book_res.read().as_ref().and_then(|b| b.clone());
    let book_title = book_opt
        .as_ref()
        .map(|b| b.title.clone())
        .unwrap_or_else(|| "Memuat Dokumen...".to_string());
    let is_empty_pdf = book_opt
        .as_ref()
        .map(|b| b.pdf_url.trim().is_empty())
        .unwrap_or(false);
    let show_canvas_stage = reader_error().is_none() && !is_empty_pdf;

    let leaf_class = {
        let origin_cls = if flip_forward() {
            "paper-turn-origin-left"
        } else {
            "paper-turn-origin-right"
        };
        let active_cls = if is_flipping() {
            "paper-turn-active"
        } else {
            ""
        };
        let turn_cls = if is_flipping() && flip_turning() {
            if flip_forward() {
                "paper-turn-forward"
            } else {
                "paper-turn-backward"
            }
        } else {
            ""
        };
        format!(
            "absolute inset-0 z-10 paper-turn-leaf {} {} {}",
            origin_cls, active_cls, turn_cls
        )
    };

    let curl_shadow_class = {
        let dir_cls = if flip_forward() {
            "page-curl-shadow-forward"
        } else {
            "page-curl-shadow-backward"
        };
        let peak_cls = if curl_shadow_peak() {
            "page-curl-shadow-peak"
        } else {
            ""
        };
        format!("page-curl-shadow {} {}", dir_cls, peak_cls)
    };

    rsx! {
        div {
            class: "fixed inset-0 w-screen h-[100dvh] overflow-hidden bg-[#141210] text-stone-100 select-none flex flex-col focus:outline-none",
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

            // Top Bar: Hanya tampil jika !is_embed
            if !is_embed {
                header { class: "shrink-0 w-full z-30 px-3 sm:px-5 py-2.5 flex items-center justify-between gap-3 bg-[#141210]/95 border-b border-white/10",
                    Link {
                        to: Route::Bookshelf {},
                        class: "inline-flex items-center gap-2 px-3.5 py-2 rounded-full bg-stone-900 hover:bg-stone-800 text-xs font-semibold text-white border border-white/15 shadow-md transition-colors cursor-pointer min-h-[40px] shrink-0",
                        span { "← Kembali ke Pustaka" }
                    }

                    p { class: "text-xs sm:text-sm font-semibold text-stone-200 truncate max-w-[46vw] sm:max-w-sm lg:max-w-md",
                        "{book_title}"
                    }
                }
            }

            // Stage Tengah: Penuh & Responsif (Mobile Portrait scroll vertikal tanpa letterboxing, Desktop fit 1 layar)
            main {
                class: "relative flex-1 min-h-0 w-full h-full flex items-start md:items-center justify-center overflow-y-auto overflow-x-hidden md:overflow-hidden [perspective:2200px] p-0 sm:p-2 pb-20 md:pb-20",

                if let Some(err) = reader_error() {
                    div { class: "m-auto flex flex-col items-center gap-3 px-5 py-6 text-center max-w-sm",
                        div { class: "w-11 h-11 rounded-full bg-rose-500/15 border border-rose-400/30 flex items-center justify-center text-rose-300",
                            svg {
                                class: "w-5 h-5",
                                fill: "none",
                                stroke: "currentColor",
                                stroke_width: "2",
                                view_box: "0 0 24 24",
                                path { d: "M12 9v4m0 4h.01M10.29 3.86L1.82 18a2 2 0 001.71 3h16.94a2 2 0 001.71-3L13.71 3.86a2 2 0 00-3.42 0z" }
                            }
                        }
                        p { class: "text-xs sm:text-sm text-stone-200 leading-relaxed", "{err}" }
                        button {
                            r#type: "button",
                            onclick: move |_| {
                                reader_error.set(None);
                                is_rendering.set(true);
                                retry_nonce.set(retry_nonce() + 1);
                                if pdfium_ready() == Some(false) {
                                    pdfium_ready.set(None);
                                    start_pdfium_bind(pdfium_ready, reader_error, status_message);
                                }
                            },
                            class: "min-h-[44px] px-5 py-2 rounded-full bg-amber-600 hover:bg-amber-500 text-xs font-semibold text-white transition-colors cursor-pointer",
                            "Coba Lagi"
                        }
                    }
                } else if is_empty_pdf {
                    if let Some(book) = book_opt.as_ref() {
                        article { class: "m-auto w-[92vw] max-w-2xl bg-[#FAF5E8] text-stone-900 rounded-2xl shadow-2xl border border-amber-200/40 p-6 sm:p-10 space-y-5",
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

                // Arsitektur Dua Lapis Kanvas:
                // - `page-under` (z-0): halaman tujuan yang dirender lebih dulu + bayangan dasar buku.
                // - `page-turning` (z-10): halaman aktif yang diputar dengan efek membalik kertas + `.page-curl-shadow`.
                div {
                    class: if show_canvas_stage {
                        "relative w-full md:w-auto md:h-full max-w-full max-h-full flex items-center justify-center my-auto [perspective:2200px]"
                    } else {
                        "hidden"
                    },
                    div {
                        class: "relative w-full md:w-auto max-w-full flex items-center justify-center [transform-style:preserve-3d]",

                        // Lapisan Bawah (z-0): halaman tujuan + penahan dimensi kotak halaman
                        canvas {
                            id: "page-under",
                            class: if is_embed {
                                "relative z-0 block w-full h-auto max-w-none rounded-none sm:rounded-sm md:w-auto md:h-auto md:max-w-full md:max-h-[calc(100dvh-6rem)] object-contain bg-[#1e1b18] shadow-[0_25px_60px_-15px_rgba(0,0,0,0.85)]"
                            } else {
                                "relative z-0 block w-full h-auto max-w-none rounded-none sm:rounded-sm md:w-auto md:h-auto md:max-w-full md:max-h-[calc(100dvh-10rem)] object-contain bg-[#1e1b18] shadow-[0_25px_60px_-15px_rgba(0,0,0,0.85)]"
                            },
                            width: "1440",
                            height: "2048",
                        }

                        // Lapisan Atas (z-10): halaman aktif yang berputar + overlay bayangan lengkung
                        div {
                            class: "{leaf_class}",
                            canvas {
                                id: "page-turning",
                                onmounted: move |_| canvas_mounted.set(true),
                                class: "absolute inset-0 w-full h-full object-contain bg-[#1e1b18] rounded-none sm:rounded-sm cursor-grab active:cursor-grabbing",
                                width: "1440",
                                height: "2048",
                            }
                            div {
                                class: "{curl_shadow_class}",
                            }
                        }
                    }
                }

                if is_rendering() && !has_rendered_once() && reader_error().is_none() {
                    div { class: "absolute inset-0 flex items-center justify-center bg-[#141210]/70 z-20 pointer-events-none",
                        div { class: "px-4 py-2 rounded-full bg-stone-900/95 text-xs font-medium text-amber-200 border border-white/15 shadow-lg",
                            span { "{status_message}" }
                        }
                    }
                }
            }

            // Satu Dock Kontrol Melayang di Bawah Tengah
            div { class: "fixed bottom-3 sm:bottom-5 left-1/2 -translate-x-1/2 z-40 flex items-center gap-1.5 sm:gap-2 px-2 py-1.5 rounded-full bg-stone-950/85 backdrop-blur-md border border-white/15 shadow-2xl",
                if let Some(toast) = flip_toast() {
                    div { class: "absolute bottom-full mb-3 left-1/2 -translate-x-1/2 whitespace-nowrap px-3.5 py-2 rounded-full bg-rose-950/95 border border-rose-400/40 text-xs font-medium text-rose-200 shadow-xl",
                        "{toast}"
                    }
                }

                if show_stt_panel() {
                    div { class: "absolute bottom-full mb-3 left-1/2 -translate-x-1/2 w-[92vw] max-w-md",
                        ReadingAssessment {
                            reference_text: extracted_text(),
                            lang: "id-ID".to_string(),
                            on_close: move |_| show_stt_panel.set(false),
                        }
                    }
                }

                if show_tts_settings() {
                    div { class: "absolute bottom-full mb-3 left-1/2 -translate-x-1/2 w-[92vw] max-w-md bg-stone-950/95 backdrop-blur-md border border-white/15 rounded-2xl p-3.5 text-xs space-y-3 shadow-2xl",
                        div { class: "grid grid-cols-1 sm:grid-cols-3 gap-3",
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
                        if let Some(warn) = tts_voice_warning() {
                            p { class: "text-[11px] text-amber-300 bg-amber-950/60 border border-amber-400/30 rounded-lg px-2.5 py-1.5",
                                "{warn}"
                            }
                        }
                    }
                }

                // 1. Tombol Prev
                button {
                    r#type: "button",
                    aria_label: "Halaman Sebelumnya",
                    disabled: active_page() == 0 || is_flipping(),
                    onclick: move |_| go_prev_dock(),
                    class: "min-w-[44px] min-h-[44px] rounded-full bg-stone-900 hover:bg-stone-800 disabled:opacity-30 disabled:cursor-not-allowed text-white flex items-center justify-center transition-colors cursor-pointer",
                    "‹"
                }

                // 2. Indikator Halaman Tunggal
                span { class: "px-2 text-xs font-mono tabular-nums text-stone-300 whitespace-nowrap",
                    "{active_page() + 1} / {total_pages()}"
                }

                // 3. Tombol Next
                button {
                    r#type: "button",
                    aria_label: "Halaman Berikutnya",
                    disabled: active_page() + 1 >= total_pages() || is_flipping(),
                    onclick: move |_| go_next_dock(),
                    class: "min-w-[44px] min-h-[44px] rounded-full bg-stone-900 hover:bg-stone-800 disabled:opacity-30 disabled:cursor-not-allowed text-white flex items-center justify-center transition-colors cursor-pointer",
                    "›"
                }

                // 4. Divider tipis
                div { class: "h-5 w-px bg-white/15" }

                // 5. Tombol TTS
                button {
                    r#type: "button",
                    aria_label: if is_speaking() { "Hentikan Suara TTS" } else { "Bacakan Teks Halaman (TTS)" },
                    onclick: trigger_tts,
                    class: format!(
                        "min-w-[44px] min-h-[44px] px-3 rounded-full text-xs font-semibold flex items-center justify-center transition-colors cursor-pointer {}",
                        if is_speaking() { "bg-rose-600 hover:bg-rose-500 text-white" } else { "bg-teal-700 hover:bg-teal-600 text-white" }
                    ),
                    if is_speaking() { "Stop" } else { "TTS" }
                }

                // 6. Tombol Rate
                button {
                    r#type: "button",
                    aria_label: "Pengaturan Rate TTS",
                    onclick: move |_| {
                        let next = !show_tts_settings();
                        show_tts_settings.set(next);
                        if next {
                            show_stt_panel.set(false);
                        }
                    },
                    class: format!(
                        "min-w-[44px] min-h-[44px] px-3 rounded-full text-xs font-semibold flex items-center justify-center transition-colors cursor-pointer {}",
                        if show_tts_settings() { "bg-stone-700 text-white" } else { "bg-stone-900 hover:bg-stone-800 text-stone-200" }
                    ),
                    "Rate"
                }

                // 7. Tombol STT
                button {
                    r#type: "button",
                    aria_label: "Uji Kelancaran Baca STT",
                    onclick: move |_| {
                        let next = !show_stt_panel();
                        show_stt_panel.set(next);
                        if next {
                            show_tts_settings.set(false);
                        }
                    },
                    class: format!(
                        "min-w-[44px] min-h-[44px] px-3 rounded-full text-xs font-semibold flex items-center justify-center transition-colors cursor-pointer {}",
                        if show_stt_panel() { "bg-emerald-500 text-stone-950" } else { "bg-stone-800 hover:bg-stone-700 text-white" }
                    ),
                    "STT"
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
