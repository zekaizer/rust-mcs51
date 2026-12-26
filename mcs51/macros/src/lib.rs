//! The attributes and `uwrite!` of the crate `mcs51`, which documents them.

mod format;

use proc_macro::{Delimiter, Group, Ident, Literal, Punct, Spacing, Span, TokenStream, TokenTree};

/// Marks the function that the start-up code calls. See `mcs51::entry`.
#[proc_macro_attribute]
pub fn entry(attribute: TokenStream, item: TokenStream) -> TokenStream {
    if let Some(token) = attribute.into_iter().next() {
        return error(token.span(), "#[entry] takes no arguments");
    }
    let function = match Function::parse(&item, "entry", "()", "-> !", |_| true) {
        Ok(function) => function,
        Err(e) => return e,
    };
    // The wrapper keeps the function itself callable from Rust only, and its symbol out of the way of `main`. The types
    // of the parameters say which tasks to start.
    let types = "_,".repeat(function.parameters);
    let tasks = "unsafe { ::mcs51::task::Task::start() },".repeat(function.parameters);
    let wrapper = format!(
        "const _: () = {{
            #[unsafe(export_name = \"main\")]
            extern \"C\" fn entry() -> ! {{ let main: fn({types}) -> ! = NAME; main({tasks}) }}
        }};"
    );
    with(item, &wrapper, &[("NAME", function.name.into())])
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
    let function = match Function::parse(&item, "interrupt", "()", "", |parameters| parameters == 0) {
        Ok(function) => function,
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
    let symbol = Literal::string(&exactly(&format!("__mcs51_vector_{number}")));
    let section = Literal::string(&format!(".mcs51.vector.{number}"));
    with(item, wrapper, &[("NAME", function.name.into()), ("SYMBOL", symbol.into()), ("SECTION", section.into())])
}

/// Marks the function of a task. See `mcs51::task`.
#[proc_macro_attribute]
pub fn task(attribute: TokenStream, item: TokenStream) -> TokenStream {
    if let Some(token) = attribute.into_iter().next() {
        return error(token.span(), "#[task] takes no arguments: the task has the name of its function");
    }
    let function = match Function::parse(&item, "task", "(main: Task<name>)", "-> !", |parameters| parameters == 1) {
        Ok(function) => function,
        Err(e) => return e,
    };
    // The type has the name of the function, which is free: functions and types have names of their own. The static tells
    // the backend and the linker of the task, see docs/contexts.md, and makes a second task of the name an error.
    let wrapper = "
        #[doc = DOC]
        #[allow(non_camel_case_types)]
        VISIBILITY enum NAME {}
        const _: () = {
            // SAFETY: only this type has this byte and this stack.
            unsafe impl ::mcs51::task::Definition for NAME {
                const SAVED_SP: *mut u8 = {
                    #[cfg_attr(target_arch = \"mcs51\", unsafe(link_section = \".mcs51.data1.bss\"))]
                    static SAVED_SP: ::mcs51::mem::Place<u8> = ::mcs51::mem::Place::zeroed();
                    (&raw const SAVED_SP).cast_mut().cast()
                };
                const STACK: unsafe fn() = {
                    unsafe extern \"Rust\" { #[link_name = STACK_SYMBOL] fn stack(); }
                    stack
                };
                #[inline(always)]
                fn run(main: ::mcs51::task::Task<Self>) -> ! { NAME(main) }
            }
            #[cfg(target_arch = \"mcs51\")]
            #[used]
            #[unsafe(export_name = SYMBOL)]
            #[unsafe(link_section = SECTION)]
            static TASK: ::mcs51::task::First = ::mcs51::task::first::<NAME>;
            #[cfg(not(target_arch = \"mcs51\"))]
            const _: ::mcs51::task::First = ::mcs51::task::first::<NAME>;
        };";
    let name = function.name.to_string();
    let name = name.trim_start_matches("r#");
    let text = |text: String| TokenTree::from(Literal::string(&text));
    let words = [
        ("DOC", text(format!("The task [`{name}`](fn@{name})."))),
        ("VISIBILITY", Group::new(Delimiter::None, function.visibility).into()),
        ("STACK_SYMBOL", text(format!("__mcs51_task_{name}_stack_start"))),
        ("SYMBOL", text(exactly(&format!("__mcs51_task_{name}")))),
        ("SECTION", text(format!(".mcs51.task.{name}"))),
        ("NAME", function.name.into()),
    ];
    with(item, wrapper, &words)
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

/// What an attribute needs to know of its function.
struct Function {
    visibility: TokenStream,
    name: Ident,
    /// How many there are.
    parameters: usize,
}

impl Function {
    /// The function in `item`. The types of a wrapper check the signature too, but this says what is wrong at the place
    /// where it is. The parameters and the result are for the message.
    fn parse(
        item: &TokenStream,
        attribute: &str,
        parameters: &str,
        result: &str,
        accepts: impl FnOnce(usize) -> bool,
    ) -> Result<Function, TokenStream> {
        let space = if result.is_empty() { "" } else { " " };
        let wanted =
            format!("#[{attribute}] needs a function of the form `fn name{parameters}{space}{result} {{ ... }}`");
        let tokens: Vec<TokenTree> = item.clone().into_iter().collect();
        let is = |token: &TokenTree, word: &str| matches!(token, TokenTree::Ident(i) if i.to_string() == word);
        let Some(at) = tokens.iter().position(|t| is(t, "fn")) else {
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
        let count = match tokens.get(at + 2) {
            Some(TokenTree::Group(list)) if list.delimiter() == Delimiter::Parenthesis => count(list.stream()),
            _ => return Err(error(name.span(), &wanted)),
        };
        let found: String = tokens[at + 3..tokens.len() - 1].iter().map(ToString::to_string).collect();
        if found != result.replace(' ', "") || !accepts(count) {
            return Err(error(name.span(), &wanted));
        }
        let start = tokens.iter().position(|t| is(t, "pub")).unwrap_or(at);
        Ok(Function { visibility: tokens[start..at].iter().cloned().collect(), name: name.clone(), parameters: count })
    }
}

/// How many parameters the list of a function has. A comma in the arguments of a type does not count.
fn count(list: TokenStream) -> usize {
    let (mut parameters, mut depth, mut is_new) = (0, 0, true);
    for token in list {
        match token.to_string().as_str() {
            "," if depth == 0 => is_new = true,
            other => {
                depth += i32::from(other == "<") - i32::from(other == ">");
                parameters += usize::from(is_new);
                is_new = false;
            }
        }
    }
    parameters
}

/// The `export_name` of a static whose symbol is `name`. Without \x01 the backend would put `_` before it, for C.
fn exactly(name: &str) -> String {
    format!("\x01{name}")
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
