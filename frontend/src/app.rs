use crate::components::{
    admin_dashboard::AdminDashboard,
    bookshelf::BookshelfView,
    loans::LoansDashboard,
    pdf_viewer::ReaderView,
};
use dioxus::prelude::*;
use uuid::Uuid;

#[derive(Clone, Routable, Debug, PartialEq)]
pub enum Route {
    #[route("/")]
    Bookshelf {},
    #[route("/read/:id")]
    ReadBook { id: Uuid },
    #[route("/embed/:id")]
    EmbedBook { id: Uuid },
    #[route("/book/:id")]
    BookDetail { id: Uuid },
    #[route("/loans")]
    Loans {},
    #[route("/admin")]
    Admin {},
}

static TAILWIND_CSS: Asset = asset!("/assets/tailwind.css");

#[component]
pub fn App() -> Element {
    rsx! {
        document::Stylesheet {
            href: "https://fonts.googleapis.com/css2?family=Fraunces:opsz,wght@9..144,600;9..144,700&family=JetBrains+Mono:wght@400;600&family=Plus+Jakarta+Sans:wght@400;500;600;700&display=swap"
        }
        document::Stylesheet { href: TAILWIND_CSS }
        document::Script {
            "if (!window.__pdfiumReady) {{ window.Module = window.Module || {{}}; window.Module.locateFile = function(f) {{ return '/' + String(f).replace(/^\\/+/, ''); }}; window.__pdfiumReady = new Promise(function(resolve, reject) {{ var settled = false; function ok(m) {{ if (settled) return; settled = true; if (m && typeof m.PDFium_Init !== 'function') {{ m.PDFium_Init = m._FPDF_InitLibrary || m.FPDF_InitLibrary || function() {{ return m.ccall('FPDF_InitLibrary', null, [], []); }}; }} if (m && typeof m._PDFium_Init !== 'function') {{ m._PDFium_Init = m._FPDF_InitLibrary || m.PDFium_Init; }} window.PDFiumModuleInstance = m; window.Module = m; window.__pdfiumRuntimeReady = true; resolve(m); }} function fail(e) {{ if (settled) return; settled = true; window.__pdfiumLoadError = String(e || 'PDFium WASM gagal dimuat'); reject(new Error(window.__pdfiumLoadError)); }} var prev = window.Module.onRuntimeInitialized; window.Module.onRuntimeInitialized = function() {{ if (typeof prev === 'function') {{ try {{ prev(); }} catch (_) {{}} }} ok(window.Module); }}; window.Module.onAbort = function(e) {{ fail('PDFium abort: ' + String(e || '')); }}; var factory = window.PDFiumModule || (typeof PDFiumModule === 'function' ? PDFiumModule : null); if (typeof factory === 'function') {{ Promise.resolve(factory({{ locateFile: window.Module.locateFile }})).then(ok, fail); return; }} if (window.Module.calledRun && window.Module.HEAPU8) {{ ok(window.Module); return; }} var existing = document.getElementById('pustaka-pdfium-js'); if (!existing) {{ var s = document.createElement('script'); s.id = 'pustaka-pdfium-js'; s.async = true; s.src = '/pdfium.js'; s.onload = function() {{ var f2 = window.PDFiumModule || (typeof PDFiumModule === 'function' ? PDFiumModule : null); if (typeof f2 === 'function') {{ Promise.resolve(f2({{ locateFile: window.Module.locateFile }})).then(ok, fail); }} else if (window.Module && window.Module.calledRun && window.Module.HEAPU8) {{ ok(window.Module); }} }}; s.onerror = function() {{ fail('Gagal mengunduh /pdfium.js'); }}; document.head.appendChild(s); }} }}); }}"
        }
        div { class: "min-h-screen w-full max-w-none mx-0 px-0 overflow-x-hidden bg-[#F6F5F1] text-slate-900 font-sans",
            Router::<Route> {}
        }
    }
}

#[component]
fn Bookshelf() -> Element {
    rsx! { BookshelfView {} }
}

#[component]
fn ReadBook(id: Uuid) -> Element {
    rsx! { ReaderView { book_id: id, is_embed: false } }
}

#[component]
fn EmbedBook(id: Uuid) -> Element {
    rsx! { ReaderView { book_id: id, is_embed: true } }
}

#[component]
fn BookDetail(id: Uuid) -> Element {
    rsx! { ReaderView { book_id: id, is_embed: false } }
}

#[component]
fn Loans() -> Element {
    rsx! { LoansDashboard {} }
}

#[component]
fn Admin() -> Element {
    rsx! { AdminDashboard {} }
}
