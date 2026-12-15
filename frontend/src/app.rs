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
            "window.Module = window.Module || {{ locateFile: function(p) {{ return '/' + p; }}, onRuntimeInitialized: function() {{ window.__pdfiumRuntimeReady = true; }}, onAbort: function(e) {{ window.__pdfiumLoadError = String(e || 'Aborted'); }} }}; if (!document.getElementById('pustaka-pdfium-js')) {{ var s = document.createElement('script'); s.id = 'pustaka-pdfium-js'; s.async = true; s.src = '/pdfium.js'; s.onerror = function() {{ window.__pdfiumLoadError = 'Gagal mengunduh /pdfium.js'; }}; document.head.appendChild(s); }}"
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
