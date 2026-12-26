//! `uwrite!(out, "text {} {name} {:02x}", arguments)` as a sequence of calls. The parser is a function of strings, so
//! that it can be tested.

use crate::error;
use proc_macro::{Delimiter, Group, Span, TokenStream, TokenTree};

/// One part of a format string. Text is source code of a string literal without its quotes.
#[derive(Debug, PartialEq)]
enum Piece {
    Text(String),
    /// The name in the braces, `None` for the next argument, and the digits and first letter of `{:x}`.
    Value(Option<String>, Option<(u8, char)>),
}

/// Splits a format string. `source` is what stands between the quotes, so `\` starts an escape.
fn pieces(source: &str) -> Result<Vec<Piece>, String> {
    let mut out = Vec::new();
    let mut text = String::new();
    let mut chars = source.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                text.push(c);
                let escaped = chars.next().ok_or("ends with `\\`")?;
                text.push(escaped);
                // The braces of `\u{...}` belong to the character.
                if escaped == 'u' {
                    text.extend(chars.by_ref().take_while(|&c| c != '}'));
                    text.push('}');
                }
            }
            '{' if chars.next_if_eq(&'{').is_some() => text.push('{'),
            '}' if chars.next_if_eq(&'}').is_some() => text.push('}'),
            '}' => return Err("`}` without `{`; write `}}` for the character".into()),
            '{' => {
                let mut inside = String::new();
                loop {
                    match chars.next() {
                        Some('}') => break,
                        Some(c) => inside.push(c),
                        None => return Err("`{` without `}`; write `{{` for the character".into()),
                    }
                }
                if !text.is_empty() {
                    out.push(Piece::Text(std::mem::take(&mut text)));
                }
                out.push(value(&inside)?);
            }
            c => text.push(c),
        }
    }
    if !text.is_empty() {
        out.push(Piece::Text(text));
    }
    Ok(out)
}

fn value(inside: &str) -> Result<Piece, String> {
    let (name, spec) = inside.split_once(':').unwrap_or((inside, ""));
    let name = name.trim();
    let is_name = name.chars().all(|c| c.is_alphanumeric() || c == '_') && !name.starts_with(|c: char| c.is_numeric());
    if !is_name {
        return Err(format!("`{{{inside}}}`: only `{{}}` and `{{name}}` select a value"));
    }
    let name = (!name.is_empty()).then(|| name.to_string());
    if spec.is_empty() {
        return Ok(Piece::Value(name, None));
    }
    let bad =
        || format!("`{{:{spec}}}` is not supported; there are `{{:x}}`, `{{:X}}` and a number of digits: `{{:04x}}`");
    let (digits, letter) = spec.split_at(spec.len() - spec.chars().next_back().map_or(0, char::len_utf8));
    let letter = match letter {
        "x" => 'a',
        "X" => 'A',
        _ => return Err(bad()),
    };
    let digits = match digits {
        "" => 1,
        d => d.strip_prefix('0').and_then(|d| d.parse().ok()).filter(|d| (1..=8).contains(d)).ok_or_else(bad)?,
    };
    Ok(Piece::Value(name, Some((digits, letter))))
}

pub fn expand(input: TokenStream, end: &str) -> Result<TokenStream, TokenStream> {
    let mut arguments = split(input).into_iter();
    let out = arguments.next().ok_or_else(|| error(Span::call_site(), "expected where to write to"))?;
    let format = arguments.next().map(|a| a.into_iter().collect::<Vec<_>>()).unwrap_or_default();
    let (span, source) = match format.as_slice() {
        [] => (Span::call_site(), String::new()),
        // A literal that comes through a `macro_rules!` macro is wrapped in a group without delimiters.
        [token] => (token.span(), token.to_string()),
        [token, ..] => return Err(error(token.span(), "expected a string literal")),
    };
    let source = if format.is_empty() {
        String::new()
    } else {
        let inner = source.trim().strip_prefix('"').and_then(|s| s.strip_suffix('"'));
        inner.ok_or_else(|| error(span, "expected a string literal between plain quotes"))?.to_string()
    };
    let values: Vec<TokenStream> = arguments.collect();

    let mut lines = String::new();
    let mut names: Vec<String> = Vec::new();
    let mut next = 0;
    for piece in pieces(&(source + end)).map_err(|e| error(span, &e))? {
        match piece {
            Piece::Text(text) => lines += &format!("::mcs51::__text!(out, \"{text}\");"),
            Piece::Value(name, hex) => {
                let index = match name {
                    None => {
                        next += 1;
                        next - 1
                    }
                    Some(name) => {
                        let known = names.iter().position(|n| *n == name).unwrap_or_else(|| {
                            names.push(name);
                            names.len() - 1
                        });
                        values.len() + known
                    }
                };
                lines += &match hex {
                    None => format!("::mcs51::fmt::Display::fmt(values.{index}, out);"),
                    Some((digits, letter)) => {
                        format!("::mcs51::fmt::Hex::hex(*values.{index}, out, {digits}, b'{letter}');")
                    }
                };
            }
        }
    }
    if next != values.len() {
        return Err(error(span, &format!("{next} times `{{}}`, but {} values", values.len())));
    }

    // { let (out, values) = (&mut (OUT), (&(VALUE), ...)); LINES }
    // `out` and `values` come into being after the arguments are evaluated, so the arguments cannot mean them.
    let borrow = |prefix: &str, value: TokenStream| {
        let mut t: TokenStream = prefix.parse().unwrap();
        t.extend([TokenTree::from(Group::new(Delimiter::Parenthesis, value))]);
        t.extend(",".parse::<TokenStream>().unwrap());
        t
    };
    let named = names.iter().map(|n| {
        let mut ident = proc_macro::Ident::new(n, span);
        ident.set_span(span.resolved_at(Span::call_site()));
        TokenStream::from(TokenTree::from(ident))
    });
    let tuple: TokenStream = values.into_iter().chain(named).map(|v| borrow("&", v)).collect();
    let mut start = borrow("&mut", out);
    start.extend([TokenTree::from(Group::new(Delimiter::Parenthesis, tuple))]);
    let mut body: TokenStream = "let (out, values) =".parse().unwrap();
    body.extend([TokenTree::from(Group::new(Delimiter::Parenthesis, start))]);
    body.extend(format!("; let _ = &values; {lines}").parse::<TokenStream>().map_err(|_| error(span, "invalid text"))?);
    Ok(TokenTree::from(Group::new(Delimiter::Brace, body)).into())
}

/// The parts between commas. An empty last part does not count.
fn split(input: TokenStream) -> Vec<TokenStream> {
    let mut parts = vec![TokenStream::new()];
    for token in input {
        if matches!(&token, TokenTree::Punct(p) if p.as_char() == ',') {
            parts.push(TokenStream::new());
        } else {
            parts.last_mut().unwrap().extend([token]);
        }
    }
    if parts.last().is_some_and(TokenStream::is_empty) {
        parts.pop();
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::{Piece::*, pieces};

    #[test]
    fn splits_text_and_values() {
        assert_eq!(pieces("").unwrap(), []);
        assert_eq!(pieces("a").unwrap(), [Text("a".into())]);
        assert_eq!(pieces("{}").unwrap(), [Value(None, None)]);
        assert_eq!(
            pieces("a {} b{x}{:x}{y:04X}").unwrap(),
            [
                Text("a ".into()),
                Value(None, None),
                Text(" b".into()),
                Value(Some("x".into()), None),
                Value(None, Some((1, 'a'))),
                Value(Some("y".into()), Some((4, 'A'))),
            ]
        );
    }

    #[test]
    fn keeps_escapes() {
        assert_eq!(pieces(r#"\"{{\u{41}}}\n"#).unwrap(), [Text(r#"\"{\u{41}}\n"#.into())]);
        assert_eq!(pieces(r"\\{}").unwrap(), [Text(r"\\".into()), Value(None, None)]);
    }

    #[test]
    fn rejects_what_it_does_not_know() {
        for bad in ["{", "}", "a}b", "{0}", "{:?}", "{:5}", "{:x?}", "{:4x}", "{:09x}", "{:00x}", "{a.b}", "{:é}"] {
            assert!(pieces(bad).is_err(), "{bad}");
        }
    }
}
