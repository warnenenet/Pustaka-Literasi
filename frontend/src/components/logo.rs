use dioxus::prelude::*;

#[component]
pub fn PustakaLogo(#[props(default = false)] light_mode: bool) -> Element {
    let bg_fill = if light_mode {
        "#FFF7ED"
    } else {
        "rgba(255, 248, 235, 0.16)"
    };
    let border_stroke = if light_mode {
        "#FDBA74"
    } else {
        "rgba(253, 230, 138, 0.55)"
    };
    let cover_stroke = if light_mode { "#9A3412" } else { "#FDE68A" };
    let page_fill = if light_mode { "#FFFFFF" } else { "#FFFDF7" };
    let ribbon_fill = if light_mode { "#E07A2B" } else { "#F59E0B" };

    rsx! {
        svg {
            view_box: "0 0 36 36",
            fill: "none",
            class: "w-7 h-7 shrink-0",
            "aria-hidden": "true",
            rect {
                x: "1.5",
                y: "1.5",
                width: "33",
                height: "33",
                rx: "9",
                fill: "{bg_fill}",
                stroke: "{border_stroke}",
                stroke_width: "1.5",
            }
            path {
                d: "M8.5 11.2C8.5 10.2 9.3 9.4 10.3 9.4C13.1 9.4 16 10.4 18 12.1C20 10.4 22.9 9.4 25.7 9.4C26.7 9.4 27.5 10.2 27.5 11.2V24.6C27.5 25.5 26.8 26.2 25.9 26.2C23.1 26.2 20.1 26.9 18 28.4C15.9 26.9 12.9 26.2 10.1 26.2C9.2 26.2 8.5 25.5 8.5 24.6V11.2Z",
                fill: "{page_fill}",
                stroke: "{cover_stroke}",
                stroke_width: "1.5",
                stroke_linejoin: "round",
            }
            path {
                d: "M18 12.1V28.2",
                stroke: "{cover_stroke}",
                stroke_width: "1.4",
                stroke_linecap: "round",
            }
            path {
                d: "M11.3 14.3H15.2M11.3 17.6H15.2M11.3 20.9H14.6",
                stroke: "#94A3B8",
                stroke_width: "1.3",
                stroke_linecap: "round",
            }
            path {
                d: "M20.8 17.6H24.7M20.8 20.9H24.7",
                stroke: "#94A3B8",
                stroke_width: "1.3",
                stroke_linecap: "round",
            }
            path {
                d: "M21.4 8.2H24.8V15.4L23.1 13.9L21.4 15.4V8.2Z",
                fill: "{ribbon_fill}",
            }
        }
    }
}
