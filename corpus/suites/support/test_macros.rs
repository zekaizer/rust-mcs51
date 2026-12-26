//! `#[test]` for crates compiled against the stand-in `std`: exports every test as a C function of its own, so that one
//! build of a crate serves one image per test. The symbol is `test:PATH`, or `panics:PATH` with `#[should_panic]`.
extern crate proc_macro;
use proc_macro::{TokenStream, TokenTree};

#[proc_macro_attribute]
pub fn test(_: TokenStream, item: TokenStream) -> TokenStream {
    let mut name = None;
    let mut after_fn = false;
    for t in item.clone() {
        if let TokenTree::Ident(i) = &t {
            let s = i.to_string();
            if after_fn {
                name = Some(s);
                break;
            }
            after_fn = s == "fn";
        }
    }
    let name = name.expect("a function");
    let text = item.to_string();
    let head = &text[..text.find('{').unwrap_or(text.len())];
    let kind = if head.contains("should_panic") { "panics" } else { "test" };
    let wrapper = format!(
        "const _: () = {{ #[unsafe(export_name = concat!(\"{kind}:\", module_path!(), \"::{name}\"))] \
         extern \"C\" fn external() {{ let _ = {name}(); }} }};"
    );
    let mut out = item;
    out.extend(wrapper.parse::<TokenStream>().unwrap());
    out
}
