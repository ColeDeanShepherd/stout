//! What a program puts on screen, independent of the platform drawing it.

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum View {
    Text(String),
}

impl View {
    pub(crate) fn to_html(&self) -> String {
        match self {
            View::Text(text) => format!("<p>{}</p>", escape(text)),
        }
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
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
