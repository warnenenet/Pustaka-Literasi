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

#[component]
pub fn App() -> Element {
    rsx! {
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
