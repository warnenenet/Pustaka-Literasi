use crate::app::Route;
use crate::components::logo::PustakaLogo;
use dioxus::prelude::*;

#[component]
pub fn PublicNavbar(
    #[props(default = "beranda".to_string())] active_tab: String,
    #[props(default = true)] wood_theme: bool,
    #[props(default = false)] show_search: bool,
    #[props(default = false)] filter_open: bool,
    #[props(default = String::new())] search_value: String,
    on_search: Option<EventHandler<String>>,
    on_beranda: Option<EventHandler<()>>,
    on_koleksi: Option<EventHandler<()>>,
    on_kategori: Option<EventHandler<()>>,
    on_rekomendasi: Option<EventHandler<()>>,
) -> Element {
    let mut drawer_open = use_signal(|| false);

    let header_cls = if wood_theme {
        "sticky top-0 z-30 w-full max-w-none mx-0 px-0 transition-colors bg-gradient-to-b from-[#452408]/70 via-[#5E330D]/45 to-[#5E330D]/25 backdrop-blur-md border-b border-white/20 text-white"
    } else {
        "sticky top-0 z-30 w-full max-w-none mx-0 px-0 transition-colors bg-white/95 backdrop-blur-md border-b border-stone-200 text-stone-900"
    };

    let nav_link_cls = |key: &str| -> &'static str {
        let is_active = if key == "kategori" {
            filter_open || active_tab == "kategori"
        } else if key == "beranda" {
            active_tab == "beranda" && !filter_open
        } else {
            active_tab == key
        };
        if is_active {
            if wood_theme {
                "whitespace-nowrap shrink-0 pb-0.5 text-white border-b-2 border-amber-200 font-semibold transition-colors cursor-pointer"
            } else {
                "whitespace-nowrap shrink-0 pb-0.5 text-stone-900 border-b-2 border-[#E07A2B] font-semibold transition-colors cursor-pointer"
            }
        } else if wood_theme {
            "whitespace-nowrap shrink-0 pb-0.5 text-amber-50/90 hover:text-white transition-colors cursor-pointer"
        } else {
            "whitespace-nowrap shrink-0 pb-0.5 text-stone-600 hover:text-stone-900 transition-colors cursor-pointer"
        }
    };

    let search_input_cls = if wood_theme {
        "w-36 lg:w-52 pl-8 pr-3 py-1.5 text-xs rounded-full bg-white/95 text-stone-900 border border-white/80 placeholder:text-stone-500 shadow-xs focus:outline-none focus-visible:ring-2 focus-visible:ring-amber-300"
    } else {
        "w-36 lg:w-52 pl-8 pr-3 py-1.5 text-xs rounded-full bg-stone-50 text-stone-900 border border-stone-200 placeholder:text-stone-500 focus:outline-none focus-visible:ring-2 focus-visible:ring-amber-300"
    };

    let login_btn_cls = if wood_theme {
        "inline-flex items-center gap-1.5 px-3.5 py-1.5 text-xs font-semibold rounded-full bg-white/95 text-[#2A1809] hover:bg-white shadow-xs whitespace-nowrap shrink-0 transition-colors cursor-pointer"
    } else {
        "inline-flex items-center gap-1.5 px-3.5 py-1.5 text-xs font-semibold rounded-full bg-stone-900 text-white hover:bg-stone-800 whitespace-nowrap shrink-0 transition-colors cursor-pointer"
    };

    rsx! {
        header { class: "{header_cls}",
            div { class: "w-full max-w-none mx-0 px-2 sm:px-4 h-16 flex items-center justify-between gap-2 lg:gap-6",
                // Zone 1: Brand Title
                Link {
                    to: Route::Bookshelf {},
                    onclick: move |_| {
                        if let Some(cb) = on_beranda {
                            cb.call(());
                        }
                    },
                    class: if wood_theme {
                        "inline-flex items-center gap-1.5 sm:gap-2 text-sm sm:text-lg font-bold tracking-tight whitespace-nowrap shrink-0 text-white drop-shadow-xs"
                    } else {
                        "inline-flex items-center gap-1.5 sm:gap-2 text-sm sm:text-lg font-bold tracking-tight whitespace-nowrap shrink-0 text-stone-900"
                    },
                    PustakaLogo { light_mode: !wood_theme }
                    span { "Pustaka Literasi" }
                }

                // Zone 2: Unified Public Navigation Links (lg+)
                nav {
                    class: "hidden lg:flex items-center gap-4 xl:gap-6 text-xs xl:text-sm font-medium",
                    "aria-label": "Navigasi Utama",
                    if let Some(cb) = on_beranda {
                        button {
                            r#type: "button",
                            onclick: move |_| cb.call(()),
                            class: nav_link_cls("beranda"),
                            "Beranda"
                        }
                    } else {
                        Link {
                            to: Route::Bookshelf {},
                            class: nav_link_cls("beranda"),
                            "Beranda"
                        }
                    }

                    if let Some(cb) = on_koleksi {
                        button {
                            r#type: "button",
                            onclick: move |_| cb.call(()),
                            class: nav_link_cls("koleksi"),
                            "Koleksi"
                        }
                    } else {
                        Link {
                            to: Route::Bookshelf {},
                            class: nav_link_cls("koleksi"),
                            "Koleksi"
                        }
                    }

                    if let Some(cb) = on_kategori {
                        button {
                            r#type: "button",
                            onclick: move |_| cb.call(()),
                            class: nav_link_cls("kategori"),
                            "Kategori"
                        }
                    } else {
                        Link {
                            to: Route::Bookshelf {},
                            class: nav_link_cls("kategori"),
                            "Kategori"
                        }
                    }

                    if let Some(cb) = on_rekomendasi {
                        button {
                            r#type: "button",
                            onclick: move |_| cb.call(()),
                            class: nav_link_cls("rekomendasi"),
                            "Rekomendasi"
                        }
                    } else {
                        Link {
                            to: Route::Bookshelf {},
                            class: nav_link_cls("rekomendasi"),
                            "Rekomendasi"
                        }
                    }

                    Link {
                        to: Route::Loans {},
                        class: nav_link_cls("loans"),
                        "Peminjaman & Reservasi"
                    }
                }

                // Zone 3: Search + Mobile/Tablet Category + Masuk + Drawer Trigger
                div { class: "flex items-center gap-1.5 sm:gap-2 shrink-0",
                    if show_search {
                        div { class: "relative hidden sm:block",
                            svg {
                                class: "w-3.5 h-3.5 text-stone-500 absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none",
                                fill: "none",
                                stroke: "currentColor",
                                stroke_width: "2",
                                view_box: "0 0 24 24",
                                "aria-hidden": "true",
                                circle { cx: "11", cy: "11", r: "8" }
                                path { d: "m21 21-4.3-4.3" }
                            }
                            input {
                                r#type: "search",
                                aria_label: "Cari judul atau penulis",
                                placeholder: "Cari buku...",
                                value: "{search_value}",
                                oninput: move |evt| {
                                    if let Some(cb) = on_search {
                                        cb.call(evt.value());
                                    }
                                },
                                class: "{search_input_cls}",
                            }
                        }
                    }

                    if let Some(cb) = on_kategori {
                        button {
                            r#type: "button",
                            aria_label: "Buka filter kategori",
                            onclick: move |_| cb.call(()),
                            class: "lg:hidden inline-flex items-center gap-1 px-2 sm:px-2.5 py-1.5 text-xs font-semibold rounded-full bg-white/90 text-[#2A1809] shadow-xs whitespace-nowrap cursor-pointer",
                            svg {
                                class: "w-3.5 h-3.5",
                                fill: "none",
                                stroke: "currentColor",
                                stroke_width: "2",
                                view_box: "0 0 24 24",
                                "aria-hidden": "true",
                                line { x1: "4", y1: "21", x2: "4", y2: "14" }
                                line { x1: "4", y1: "10", x2: "4", y2: "3" }
                                line { x1: "12", y1: "21", x2: "12", y2: "12" }
                                line { x1: "12", y1: "8", x2: "12", y2: "3" }
                                line { x1: "20", y1: "21", x2: "20", y2: "16" }
                                line { x1: "20", y1: "12", x2: "20", y2: "3" }
                                line { x1: "2", y1: "14", x2: "6", y2: "14" }
                                line { x1: "10", y1: "8", x2: "14", y2: "8" }
                                line { x1: "18", y1: "16", x2: "22", y2: "16" }
                            }
                            span { class: "hidden sm:inline", "Kategori" }
                        }
                    }

                    Link {
                        to: Route::Admin {},
                        class: "{login_btn_cls}",
                        svg {
                            class: "w-3.5 h-3.5",
                            fill: "none",
                            stroke: "currentColor",
                            stroke_width: "2",
                            view_box: "0 0 24 24",
                            "aria-hidden": "true",
                            path { d: "M19 21v-2a4 4 0 0 0-4-4H9a4 4 0 0 0-4 4v2" }
                            circle { cx: "12", cy: "7", r: "4" }
                        }
                        span { "Masuk" }
                    }

                    button {
                        r#type: "button",
                        aria_label: "Buka menu navigasi",
                        onclick: move |_| drawer_open.set(!drawer_open()),
                        class: if wood_theme {
                            "lg:hidden px-2.5 sm:px-3 py-1.5 text-xs font-semibold rounded-full bg-stone-900/75 border border-white/25 text-white hover:bg-stone-900 whitespace-nowrap cursor-pointer"
                        } else {
                            "lg:hidden px-2.5 sm:px-3 py-1.5 text-xs font-semibold rounded-full bg-stone-100 border border-stone-300 text-stone-900 hover:bg-stone-200 whitespace-nowrap cursor-pointer"
                        },
                        "Menu"
                    }
                }
            }
        }

        if drawer_open() {
            div {
                class: "fixed inset-0 z-50 flex justify-end bg-black/45 backdrop-blur-xs",
                onclick: move |_| drawer_open.set(false),
                aside {
                    class: "h-full w-72 max-w-[85vw] bg-white border-l border-stone-200 shadow-2xl p-5 flex flex-col gap-4",
                    onclick: move |evt| evt.stop_propagation(),
                    div { class: "flex items-center justify-between pb-3 border-b border-stone-200",
                        h2 { class: "text-sm font-bold text-stone-900", "Menu Pustaka Literasi" }
                        button {
                            r#type: "button",
                            class: "text-xs font-semibold text-stone-500 hover:text-stone-900 cursor-pointer",
                            onclick: move |_| drawer_open.set(false),
                            "Tutup"
                        }
                    }
                    nav { class: "flex flex-col gap-1.5 text-sm font-medium",
                        if let Some(cb) = on_beranda {
                            button {
                                r#type: "button",
                                class: "text-left px-3 py-2.5 rounded-lg text-stone-800 hover:bg-amber-50 font-semibold cursor-pointer",
                                onclick: move |_| {
                                    drawer_open.set(false);
                                    cb.call(());
                                },
                                "Beranda"
                            }
                        } else {
                            Link {
                                to: Route::Bookshelf {},
                                onclick: move |_| drawer_open.set(false),
                                class: "px-3 py-2.5 rounded-lg text-stone-800 hover:bg-amber-50 font-semibold",
                                "Beranda"
                            }
                        }

                        if let Some(cb) = on_koleksi {
                            button {
                                r#type: "button",
                                class: "text-left px-3 py-2.5 rounded-lg text-stone-700 hover:bg-stone-100 cursor-pointer",
                                onclick: move |_| {
                                    drawer_open.set(false);
                                    cb.call(());
                                },
                                "Koleksi"
                            }
                        } else {
                            Link {
                                to: Route::Bookshelf {},
                                onclick: move |_| drawer_open.set(false),
                                class: "px-3 py-2.5 rounded-lg text-stone-700 hover:bg-stone-100",
                                "Koleksi"
                            }
                        }

                        if let Some(cb) = on_kategori {
                            button {
                                r#type: "button",
                                class: "text-left px-3 py-2.5 rounded-lg text-stone-700 hover:bg-stone-100 cursor-pointer",
                                onclick: move |_| {
                                    drawer_open.set(false);
                                    cb.call(());
                                },
                                "Kategori"
                            }
                        } else {
                            Link {
                                to: Route::Bookshelf {},
                                onclick: move |_| drawer_open.set(false),
                                class: "px-3 py-2.5 rounded-lg text-stone-700 hover:bg-stone-100",
                                "Kategori"
                            }
                        }

                        if let Some(cb) = on_rekomendasi {
                            button {
                                r#type: "button",
                                class: "text-left px-3 py-2.5 rounded-lg text-stone-700 hover:bg-stone-100 cursor-pointer",
                                onclick: move |_| {
                                    drawer_open.set(false);
                                    cb.call(());
                                },
                                "Rekomendasi"
                            }
                        } else {
                            Link {
                                to: Route::Bookshelf {},
                                onclick: move |_| drawer_open.set(false),
                                class: "px-3 py-2.5 rounded-lg text-stone-700 hover:bg-stone-100",
                                "Rekomendasi"
                            }
                        }

                        Link {
                            to: Route::Loans {},
                            onclick: move |_| drawer_open.set(false),
                            class: "px-3 py-2.5 rounded-lg text-stone-700 hover:bg-stone-100",
                            "Peminjaman & Reservasi"
                        }

                        div { class: "pt-2 mt-1 border-t border-stone-200",
                            Link {
                                to: Route::Admin {},
                                onclick: move |_| drawer_open.set(false),
                                class: "block text-center px-3 py-2.5 rounded-lg bg-[#2A1809] text-amber-50 font-semibold",
                                "Masuk / Panel Pengelola"
                            }
                        }
                    }
                }
            }
        }
    }
}
