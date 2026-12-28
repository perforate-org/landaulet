//! The attribute's arguments as the text that `landaulet-core` reads.

use proc_macro2::{Delimiter, Spacing, TokenStream, TokenTree};

/// A declaration, which reads the same in every language, and the name that Rust adds to it.
pub(crate) struct Arguments {
    pub(crate) cost: String,
    pub(crate) name: Option<String>,
}

impl Arguments {
    /// Takes `name: ...` out of the arguments, which have commas between them.
    pub(crate) fn read(arguments: TokenStream) -> Self {
        let tokens: Vec<_> = arguments.into_iter().collect();
        let is_comma =
            |token: &TokenTree| matches!(token, TokenTree::Punct(it) if it.as_char() == ',');
        let (mut costs, mut name) = (Vec::new(), None);
        for item in tokens.split(is_comma) {
            let item = text(item.iter().cloned());
            match item.strip_prefix("name :") {
                Some(given) => name = Some(given.trim().to_owned()),
                None => costs.push(item),
            }
        }
        Self {
            cost: costs.join(", "),
            name,
        }
    }
}

/// The tokens with a space between them, but none in names such as `x.len` and `Self::MAX`.
fn text(tokens: impl IntoIterator<Item = TokenTree>) -> String {
    let mut text = String::new();
    for token in tokens {
        match token {
            TokenTree::Group(group) => {
                let (open, close) = match group.delimiter() {
                    Delimiter::Parenthesis => ("(", ")"),
                    Delimiter::Brace => ("{", "}"),
                    Delimiter::Bracket => ("[", "]"),
                    Delimiter::None => ("", ""),
                };
                text += open;
                text += &self::text(group.stream());
                text += close;
            }
            TokenTree::Ident(ident) => text += ident.to_string().trim_start_matches("r#"),
            TokenTree::Punct(punct) => {
                text.push(punct.as_char());
                if punct.spacing() == Spacing::Joint {
                    continue;
                }
            }
            TokenTree::Literal(literal) => text += &literal.to_string(),
        }
        text.push(' ');
    }
    let text = text.replace(" :: ", "::").replace(" . ", ".");
    text.trim_end().to_owned()
}
