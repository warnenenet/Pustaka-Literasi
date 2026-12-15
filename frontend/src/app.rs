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
            "if (!window.__pdfiumReady) {{ window.Module = window.Module || {{}}; window.Module.locateFile = function(f) {{ return '/' + String(f).replace(/^\\/+/, ''); }}; window.__pdfiumReady = new Promise(function(resolve, reject) {{ var settled = false; function ok(m) {{ if (settled) return; settled = true; window.PDFiumModuleInstance = m; window.__pdfiumRuntimeReady = true; resolve(m); }} function fail(e) {{ if (settled) return; settled = true; window.__pdfiumLoadError = String(e || 'PDFium WASM gagal dimuat'); reject(new Error(window.__pdfiumLoadError)); }} var prev = window.Module.onRuntimeInitialized; window.Module.onRuntimeInitialized = function() {{ if (typeof prev === 'function') {{ try {{ prev(); }} catch (_) {{}} }} ok(window.Module); }}; window.Module.onAbort = function(e) {{ fail('PDFium abort: ' + String(e || '')); }}; if (typeof window.PDFiumModule === 'function') {{ Promise.resolve(window.PDFiumModule({{ locateFile: window.Module.locateFile }})).then(ok, fail); return; }} if (window.Module.calledRun && window.Module.HEAPU8) {{ ok(window.Module); return; }} var existing = document.getElementById('pustaka-pdfium-js'); if (!existing) {{ var s = document.createElement('script'); s.id = 'pustaka-pdfium-js'; s.async = true; s.src = '/pdfium.js'; s.onload = function() {{ if (typeof window.PDFiumModule === 'function') {{ Promise.resolve(window.PDFiumModule({{ locateFile: window.Module.locateFile }})).then(ok, fail); }} else if (window.Module && window.Module.calledRun && window.Module.HEAPU8) {{ ok(window.Module); }} }}; s.onerror = function() {{ fail('Gagal mengunduh /pdfium.js'); }}; document.head.appendChild(s); }} }}); }}"
        }
        div { class: "min-h-screen bg-[#F6F5F1] text-slate-900 font-sans",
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
