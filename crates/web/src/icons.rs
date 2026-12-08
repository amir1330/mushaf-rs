use leptos::prelude::*;

fn svg(body: &str) -> String {
    format!(
        r#"<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">{body}</svg>"#
    )
}

pub fn icon(name: &str) -> impl IntoView {
    let body = match name {
        "search" => r#"<circle cx="7" cy="7" r="4.5"/><path d="M10.5 10.5 14 14"/>"#,
        "menu" => r#"<path d="M2 4h12M2 8h12M2 12h12"/>"#,
        "sidebar" => r#"<rect x="2" y="3" width="12" height="10" rx="2"/><path d="M6 3v10"/>"#,
        "sliders" => {
            r#"<path d="M2 5h6M12 5h2M2 11h2M8 11h6"/><circle cx="10" cy="5" r="1.6"/><circle cx="6" cy="11" r="1.6"/>"#
        }
        "close" => r#"<path d="m4 4 8 8M12 4l-8 8"/>"#,
        "left" => r#"<path d="m10 3.5-4.5 4.5 4.5 4.5"/>"#,
        "right" => r#"<path d="m6 3.5 4.5 4.5L6 12.5"/>"#,
        "up" => r#"<path d="m4 10 4-4 4 4"/>"#,
        "down" => r#"<path d="m4 6 4 4 4-4"/>"#,
        "bookmark" => r#"<path d="M4 2.5h8v11L8 10.5l-4 3z"/>"#,
        "copy" => {
            r#"<rect x="5.5" y="5.5" width="8" height="8" rx="1.5"/><path d="M10.5 5.5v-2a1 1 0 0 0-1-1h-6a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2"/>"#
        }
        "settings" => {
            r#"<circle cx="8" cy="8" r="2.2"/><path d="M8 1.5v1.6M8 12.9v1.6M1.5 8h1.6M12.9 8h1.6M3.4 3.4l1.1 1.1M11.5 11.5l1.1 1.1M12.6 3.4l-1.1 1.1M4.5 11.5l-1.1 1.1"/>"#
        }
        "sun" => {
            r#"<circle cx="8" cy="8" r="2.6"/><path d="M8 1.5v1.3M8 13.2v1.3M1.5 8h1.3M13.2 8h1.3M3.4 3.4l.9.9M11.7 11.7l.9.9M12.6 3.4l-.9.9M4.3 11.7l-.9.9"/>"#
        }
        "moon" => r#"<path d="M13 9.4A5.6 5.6 0 0 1 6.6 3 5.6 5.6 0 1 0 13 9.4Z"/>"#,
        "arrow" => r#"<path d="M3 8h10M9 4l4 4-4 4"/>"#,
        "check" => r#"<path d="m3 8.5 3.2 3L13 4.5"/>"#,
        "book" => {
            r#"<path d="M2.5 3.2c2-.9 3.8-.9 5.5.2 1.7-1.1 3.5-1.1 5.5-.2v9.4c-2-.9-3.8-.9-5.5.2-1.7-1.1-3.5-1.1-5.5-.2z"/><path d="M8 3.4v9.6"/>"#
        }
        _ => "",
    };
    view! { <span class="ic" inner_html=svg(body)></span> }
}
