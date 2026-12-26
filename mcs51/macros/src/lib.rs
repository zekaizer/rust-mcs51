//! The attributes and `uwrite!` of the crate `mcs51`, which documents them.

mod format;

use proc_macro::{Delimiter, Group, Ident, Literal, Punct, Spacing, Span, TokenStream, TokenTree};

/// Marks the function that the start-up code calls. See `mcs51::entry`.
#[proc_macro_attribute]
pub fn entry(attribute: TokenStream, item: TokenStream) -> TokenStream {
    if let Some(token) = attribute.into_iter().next() {
        return error(token.span(), "#[entry] takes no arguments");
    }
    let name = match function(&item, "entry", true) {
        Ok(name) => name,
        Err(e) => return e,
    };
    // The wrapper keeps the function itself callable from Rust only, and its symbol out of the way of `main`.
    let wrapper = "const _: () = {
        #[unsafe(export_name = \"main\")]
        extern \"C\" fn entry() -> ! { let main: fn() -> ! = NAME; main() }
    };";
    with(item, wrapper, &[("NAME", name.into())])
}

/// Marks an interrupt handler. See `mcs51::interrupt`.
#[proc_macro_attribute]
pub fn interrupt(attribute: TokenStream, item: TokenStream) -> TokenStream {
    const USAGE: &str = "expected the number of the interrupt or its name, one of EXT0, TIMER0, EXT1, TIMER1, SERIAL \
                         and TIMER2: #[interrupt(TIMER0)]";
    let mut tokens = attribute.into_iter();
    let (Some(token), None) = (tokens.next(), tokens.next()) else {
        return error(Span::call_site(), USAGE);
    };
    let number: u8 = match token.to_string().as_str() {
        "EXT0" => 0,
        "TIMER0" => 1,
        "EXT1" => 2,
        "TIMER1" => 3,
        "SERIAL" => 4,
        "TIMER2" => 5,
        other => match other.parse() {
            Ok(n) if n < 32 => n,
            Ok(_) => return error(token.span(), "an interrupt has a number from 0 to 31"),
            Err(_) => return error(token.span(), USAGE),
        },
    };
    let name = match function(&item, "interrupt", false) {
        Ok(name) => name,
        Err(e) => return e,
    };
    // The backend turns a function whose address is in such a section into a handler that saves what it uses and ends
    // with `reti`. That must not be called from Rust, so it is a function of its own that nothing can name. The name
    // of the static makes a second handler for the same interrupt an error.
    let wrapper = "const _: () = {
        extern \"C\" fn handler() { let handler: fn() = NAME; handler() }
        #[cfg(target_arch = \"mcs51\")]
        #[used]
        #[unsafe(export_name = SYMBOL)]
        #[unsafe(link_section = SECTION)]
        static VECTOR: extern \"C\" fn() = handler;
        #[cfg(not(target_arch = \"mcs51\"))]
        const _: extern \"C\" fn() = handler;
    };";
    let symbol = Literal::string(&format!("__mcs51_vector_{number}"));
    let section = Literal::string(&format!(".mcs51.vector.{number}"));
    with(item, wrapper, &[("NAME", name.into()), ("SYMBOL", symbol.into()), ("SECTION", section.into())])
}

/// Writes text and numbers without `core::fmt`. See `mcs51::uwrite`.
#[proc_macro]
pub fn uwrite(input: TokenStream) -> TokenStream {
    format::expand(input, "").unwrap_or_else(|e| e)
}

/// Like `uwrite!`, with `\r\n` at the end. See `mcs51::uwriteln`.
#[proc_macro]
pub fn uwriteln(input: TokenStream) -> TokenStream {
    format::expand(input, "\\r\\n").unwrap_or_else(|e| e)
}

/// The name of the function in `item`. The types of a wrapper check the signature too, but this says what is wrong at
/// the place where it is.
fn function(item: &TokenStream, attribute: &str, diverges: bool) -> Result<Ident, TokenStream> {
    let wanted = format!(
        "#[{attribute}] needs a function of the form `fn name(){} {{ ... }}`",
        if diverges { " -> !" } else { "" }
    );
    let tokens: Vec<TokenTree> = item.clone().into_iter().collect();
    let at = tokens.iter().position(|t| matches!(t, TokenTree::Ident(i) if i.to_string() == "fn"));
    let Some(at) = at else {
        return Err(error(tokens.first().map_or(Span::call_site(), TokenTree::span), &wanted));
    };
    if let Some(TokenTree::Ident(word)) = at.checked_sub(1).map(|i| &tokens[i])
        && matches!(word.to_string().as_str(), "unsafe" | "async" | "const")
    {
        return Err(error(word.span(), &wanted));
    }
    let Some(TokenTree::Ident(name)) = tokens.get(at + 1) else {
        return Err(error(tokens[at].span(), &wanted));
    };
    let signature: Vec<String> = tokens[at + 2..tokens.len() - 1].iter().map(ToString::to_string).collect();
    let expected: &[&str] = if diverges { &["()", "-", ">", "!"] } else { &["()"] };
    if signature != expected {
        return Err(error(name.span(), &wanted));
    }
    Ok(name.clone())
}

/// `item`, inlined into its wrapper, which is `template` with some of its words replaced.
fn with(item: TokenStream, template: &str, words: &[(&str, TokenTree)]) -> TokenStream {
    let template: TokenStream = template.parse().expect("the template is valid");
    let mut out: TokenStream = "#[inline(always)]".parse().expect("the attribute is valid");
    out.extend(item);
    out.extend(replace(template, words));
    out
}

fn replace(tokens: TokenStream, words: &[(&str, TokenTree)]) -> TokenStream {
    tokens
        .into_iter()
        .map(|token| match token {
            TokenTree::Ident(i) => {
                let word = i.to_string();
                words.iter().find(|(w, _)| *w == word).map_or(TokenTree::Ident(i), |(_, t)| t.clone())
            }
            TokenTree::Group(g) => Group::new(g.delimiter(), replace(g.stream(), words)).into(),
            other => other,
        })
        .collect()
}

/// `::core::compile_error! { "message" }` at `span`.
fn error(span: Span, message: &str) -> TokenStream {
    let mut text = Literal::string(message);
    text.set_span(span);
    let mut body = Group::new(Delimiter::Brace, TokenTree::from(text).into());
    body.set_span(span);
    let punct = |c, spacing| {
        let mut p = Punct::new(c, spacing);
        p.set_span(span);
        TokenTree::from(p)
    };
    TokenStream::from_iter([
        punct(':', Spacing::Joint),
        punct(':', Spacing::Alone),
        Ident::new("core", span).into(),
        punct(':', Spacing::Joint),
        punct(':', Spacing::Alone),
        Ident::new("compile_error", span).into(),
        punct('!', Spacing::Alone),
        body.into(),
    ])
}
