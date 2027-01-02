//! What a program puts on screen, independent of the platform drawing it.

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum View {
    Text(String),
    Column(Vec<View>),
    Button {
        label: String,
        action: String,
        value: String,
    },
    TextEntry {
        label: String,
        button: String,
        action: String,
    },
}

impl View {
    pub(crate) fn to_html(&self) -> String {
        match self {
            View::Text(text) => format!("<p>{}</p>", escape(text)),
            View::Column(views) => format!(
                "<div>{}</div>",
                views.iter().map(View::to_html).collect::<String>()
            ),
            View::Button {
                label,
                action,
                value,
            } => format!(
                "<button type=\"button\" data-action=\"{}\" data-value=\"{}\">{}</button>",
                escape(action),
                escape(value),
                escape(label)
            ),
            View::TextEntry {
                label,
                button,
                action,
            } => format!(
                "<form data-action=\"{}\"><label>{}<input name=\"value\" required></label><button type=\"submit\">{}</button></form>",
                escape(action),
                escape(label),
                escape(button)
            ),
        }
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_never_treated_as_markup() {
        let html = View::Text("<b>&amp;</b>".to_owned()).to_html();
        assert_eq!(html, "<p>&lt;b&gt;&amp;amp;&lt;/b&gt;</p>");
    }
}
