//! The names that C code from SDCC knows functions and variables by: `_` and the name in the source.
//!
//! This is so for everything that has a name of its own in the object file and the convention of C, that is, for
//! functions as in `abi.rs`, and for each `static`, which has no ABI string that a crate could tell another. A name in
//! `#[export_name]` or `#[link_name]` is one in the source of C too, unless it begins with `\x01`, which LLVM uses in
//! the same way: the rest of it is the symbol.
//!
//! Functions with the ABI of Rust keep the name that they are given. Assembly and LLVM IR of ours have such names.

use rustc_hir::def::DefKind;
use rustc_middle::middle::codegen_fn_attrs::CodegenFnAttrFlags;
use rustc_middle::middle::exported_symbols::{ExportedSymbol, SymbolExportInfo};
use rustc_middle::ty::{Instance, InstanceKind, SymbolName, TyCtxt};
use rustc_middle::util::Providers;
use rustc_span::def_id::{CrateNum, DefId};

use crate::{abi, original};

pub(crate) fn provide(providers: &mut Providers) {
    providers.queries.symbol_name = symbol_name;
    providers.extern_queries.exported_non_generic_symbols = exported_symbols_of_other_crate;
}

fn symbol_name<'tcx>(tcx: TyCtxt<'tcx>, instance: Instance<'tcx>) -> SymbolName<'tcx> {
    match instance.def {
        InstanceKind::Item(def) => name_for_c(tcx, def),
        _ => None,
    }
    .unwrap_or_else(|| (original().queries.symbol_name)(tcx, instance))
}

/// rustc keeps the functions and variables with these symbols when it optimizes the whole program. It does not ask the
/// query above for the names in other crates.
fn exported_symbols_of_other_crate<'tcx>(
    tcx: TyCtxt<'tcx>,
    krate: CrateNum,
) -> &'tcx [(ExportedSymbol<'tcx>, SymbolExportInfo)] {
    let symbols = (original().extern_queries.exported_non_generic_symbols)(tcx, krate);
    tcx.arena.alloc_from_iter(symbols.iter().map(|&(symbol, info)| match symbol {
        ExportedSymbol::NonGeneric(def) if let Some(name) = name_for_c(tcx, def) => {
            (ExportedSymbol::NoDefId(name), info)
        }
        _ => (symbol, info),
    }))
}

/// Nothing if the item has a mangled name or one that is not for C.
fn name_for_c<'tcx>(tcx: TyCtxt<'tcx>, def: DefId) -> Option<SymbolName<'tcx>> {
    let is_for_c = match tcx.def_kind(def) {
        DefKind::Fn | DefKind::AssocFn => abi::is_sdcc(tcx.fn_sig(def).skip_binder().abi()),
        DefKind::Static { .. } => true,
        _ => false,
    };
    if !is_for_c || abi::has_runtime(tcx, def.krate) {
        return None;
    }
    let attributes = tcx.codegen_fn_attrs(def);
    let own_names =
        CodegenFnAttrFlags::RUSTC_STD_INTERNAL_SYMBOL | CodegenFnAttrFlags::EXTERNALLY_IMPLEMENTABLE_ITEM;
    if attributes.flags.intersects(own_names) {
        return None;
    }
    let name = match attributes.symbol_name {
        Some(name) => name,
        None if attributes.flags.contains(CodegenFnAttrFlags::NO_MANGLE) => tcx.item_name(def),
        None => return None,
    };
    let name = match name.as_str().strip_prefix('\x01') {
        Some(exact) => exact.to_string(),
        None => format!("_{name}"),
    };
    Some(SymbolName::new(tcx, &name))
}
