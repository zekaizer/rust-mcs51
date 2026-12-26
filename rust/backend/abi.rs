//! How functions with an ABI string of C pass arguments and results on the 8051.
//!
//! `extern "C"`, `"C-unwind"` and `"system"` are the calling convention of SDCC (docs/adr/0006). The backend in LLVM
//! knows it under a number and assigns the registers and variables: see "The convention of SDCC" in
//! llvm/lib/Target/MCS51/README.md. What rustc has to decide is the type of each value in the LLVM IR:
//!
//! | Value                        | Type in LLVM                                             |
//! |------------------------------|----------------------------------------------------------|
//! | integer, `bool`, `char`      | the same integer, at most 64 bits                        |
//! | `f32`                        | `float`                                                  |
//! | pointer, reference           | `ptr`: LLVM adds the byte that names the memory          |
//! | pointer to a function        | `i16`: C has 2 bytes for it, not the 3 of other pointers |
//! | no size                      | not passed                                               |
//! | anything else, `...`         | an error                                                 |
//!
//! `core` and `compiler_builtins` are different. The functions that they declare with `extern "C"` are those that LLVM
//! calls by itself, so they have the convention of our runtime library:
//!
//! | Value                              | Argument                          | Result                            |
//! |------------------------------------|-----------------------------------|-----------------------------------|
//! | scalar of at most 8 bytes          | as it is                          | as it is                          |
//! | struct or union of at most 8 bytes | one integer of 1, 2, 4 or 8 bytes | the same integer                  |
//! | larger struct or union             | 16-bit words                      | through a pointer, passed first   |
//! | no size                            | not passed                        | nothing                           |
//!
//! rustc keeps these rules per architecture in `rustc_target`, which cannot be extended from outside and panics for an
//! architecture it does not know. So the two queries that describe a call are replaced. For Rust's own ABIs they
//! return the original answer. For any other they ask the original query about the same signature as `extern "Rust"`
//! and correct what is different there: aggregates, and scalars of 8 bytes, which Rust returns through a pointer.

use rustc_abi::{
    BackendRepr, CanonAbi, ExternAbi, Float, Integer, Primitive, Reg, RegKind, Size, Variants, X86Call,
};
use rustc_middle::ty::layout::{FnAbiError, LayoutCx, TyAndLayout};
use rustc_middle::ty::{self, Ty, TyCtxt};
use rustc_middle::util::Providers;
use rustc_span::DUMMY_SP;
use rustc_span::def_id::CrateNum;
use rustc_span::sym;
use rustc_target::callconv::{ArgAbi, ArgAttributes, FnAbi, Uniform};

use crate::original;

type Answer<'tcx> = Result<&'tcx FnAbi<'tcx, Ty<'tcx>>, &'tcx FnAbiError<'tcx>>;
type ExtraArgs<'tcx> = &'tcx ty::List<Ty<'tcx>>;
type OfFnPtr<'tcx> = ty::PseudoCanonicalInput<'tcx, (ty::PolyFnSig<'tcx>, ExtraArgs<'tcx>)>;
type OfInstance<'tcx> = ty::PseudoCanonicalInput<'tcx, (ty::Instance<'tcx>, ExtraArgs<'tcx>)>;

pub(crate) fn provide(providers: &mut Providers) {
    providers.queries.fn_abi_of_fn_ptr = fn_abi_of_fn_ptr;
    providers.queries.fn_abi_of_instance_no_deduced_attrs = fn_abi_of_instance;
}

/// Whether functions with this ABI string have the convention of SDCC.
pub(crate) fn is_sdcc(abi: ExternAbi) -> bool {
    matches!(abi, ExternAbi::C { .. } | ExternAbi::System { .. })
}

/// Whether the crate declares the functions of our runtime library.
pub(crate) fn has_runtime(tcx: TyCtxt<'_>, krate: CrateNum) -> bool {
    tcx.is_compiler_builtins(krate) || tcx.crate_name(krate) == sym::core
}

fn fn_abi_of_fn_ptr<'tcx>(tcx: TyCtxt<'tcx>, query: OfFnPtr<'tcx>) -> Answer<'tcx> {
    let (sig, _) = query.value;
    if sig.abi().is_rustic_abi() {
        (original().queries.fn_abi_of_fn_ptr)(tcx, query)
    } else if is_sdcc(sig.abi()) {
        sdcc_abi(tcx, query, |why| {
            tcx.dcx().span_err(DUMMY_SP, format!("cannot call a pointer of the type `{sig}`: {why}"));
        })
    } else {
        runtime_abi(tcx, query)
    }
}

fn fn_abi_of_instance<'tcx>(tcx: TyCtxt<'tcx>, query: OfInstance<'tcx>) -> Answer<'tcx> {
    let (instance, extra_args) = query.value;
    let ty = instance.ty(tcx, query.typing_env);
    // Closures and coroutines have no ABI of their own to choose.
    if let ty::FnDef(..) = ty.kind()
        && let sig = ty.fn_sig(tcx)
        && !sig.abi().is_rustic_abi()
    {
        let def = instance.def_id();
        let query = query.typing_env.as_query_input((sig, extra_args));
        if !is_sdcc(sig.abi()) || has_runtime(tcx, def.krate) {
            return runtime_abi(tcx, query);
        }
        return sdcc_abi(tcx, query, |why| {
            let name = tcx.def_path_str(def);
            tcx.dcx().span_err(tcx.def_span(def), format!("`{name}` cannot be `extern {}`: {why}", sig.abi()));
        });
    }
    (original().queries.fn_abi_of_instance_no_deduced_attrs)(tcx, query)
}

/// The answer for the same signature with the ABI of Rust. The scalars in it are what they are in C.
fn as_rust<'tcx>(tcx: TyCtxt<'tcx>, query: OfFnPtr<'tcx>) -> Result<FnAbi<'tcx, Ty<'tcx>>, &'tcx FnAbiError<'tcx>> {
    let (sig, extra_args) = query.value;
    let sig = sig.map_bound(|mut sig| {
        sig.fn_sig_kind = sig.fn_sig_kind.set_abi(ExternAbi::Rust);
        sig
    });
    (original().queries.fn_abi_of_fn_ptr)(tcx, query.typing_env.as_query_input((sig, extra_args))).cloned()
}

fn sdcc_abi<'tcx>(tcx: TyCtxt<'tcx>, query: OfFnPtr<'tcx>, refuse: impl Fn(String)) -> Answer<'tcx> {
    let mut abi = as_rust(tcx, query)?;
    let cx = LayoutCx::new(tcx, query.typing_env);
    if abi.c_variadic {
        refuse("the backend does not support variable arguments of SDCC".into());
    }
    if let Some(obstacle) = obstacle(abi.ret.layout) {
        refuse(format!("the result is {obstacle}"));
    }
    for (n, arg) in abi.args.iter().enumerate() {
        if let Some(obstacle) = obstacle(arg.layout) {
            refuse(format!("argument {} is {obstacle}", n + 1));
        }
    }
    abi.conv = CanonAbi::X86(X86Call::Stdcall); // MCS51::SDCC in LLVM
    lower_result(&mut abi.ret);
    abi.args.iter_mut().for_each(lower_argument);
    for value in abi.args.iter_mut().chain([&mut abi.ret]) {
        if is_scalar_pointer(value.layout) && is_function(&cx, value.layout) {
            value.cast_to(Reg::i16());
        }
    }
    Ok(tcx.arena.alloc(abi))
}

/// Why the convention of SDCC has no place for such a value.
fn obstacle(layout: TyAndLayout<'_>) -> Option<String> {
    if layout.is_zst() {
        return None;
    }
    let BackendRepr::Scalar(scalar) = layout.backend_repr else {
        let kind = match layout.ty.kind() {
            ty::RawPtr(..) | ty::Ref(..) => "with more than an address",
            _ => "by value, which the backend does not support: pass a pointer to it",
        };
        return Some(format!("`{}` {kind}", layout.ty));
    };
    match scalar.primitive() {
        Primitive::Int(Integer::I128, _) => Some(format!("`{}`: SDCC has no integer of 128 bits", layout.ty)),
        Primitive::Float(Float::F64) => Some(format!("`{}`: `double` is `f32` for SDCC", layout.ty)),
        Primitive::Float(Float::F16 | Float::F128) => Some(format!("`{}`: SDCC has no such type", layout.ty)),
        _ => None,
    }
}

fn is_scalar_pointer(layout: TyAndLayout<'_>) -> bool {
    matches!(layout.backend_repr, BackendRepr::Scalar(scalar) if matches!(scalar.primitive(), Primitive::Pointer(_)))
}

/// Whether the pointer that `layout` consists of leads to a function, as in `Option<fn()>`.
fn is_function<'tcx>(cx: &LayoutCx<'tcx>, layout: TyAndLayout<'tcx>) -> bool {
    match layout.ty.kind() {
        ty::FnPtr(..) => return true,
        ty::RawPtr(..) | ty::Ref(..) => return false,
        _ => {}
    }
    let in_fields = |layout: TyAndLayout<'tcx>| {
        (0..layout.fields.count()).map(|i| layout.field(cx, i)).any(|field| !field.is_zst() && is_function(cx, field))
    };
    match &layout.variants {
        Variants::Multiple { variants, .. } => variants.indices().any(|i| in_fields(layout.for_variant(cx, i))),
        _ => in_fields(layout),
    }
}

/// The convention of our runtime library.
fn runtime_abi<'tcx>(tcx: TyCtxt<'tcx>, query: OfFnPtr<'tcx>) -> Answer<'tcx> {
    let mut abi = as_rust(tcx, query)?;
    abi.conv = CanonAbi::C;
    lower_result(&mut abi.ret);
    abi.args.iter_mut().for_each(lower_argument);
    Ok(tcx.arena.alloc(abi))
}

fn lower_argument<'tcx>(arg: &mut ArgAbi<'tcx, Ty<'tcx>>) {
    if let Some(size) = aggregate_size(arg) {
        match one_integer(size) {
            Some(integer) => arg.cast_to(integer),
            None => arg.cast_to(Uniform::new(Reg::i16(), size)),
        }
    }
}

fn lower_result<'tcx>(ret: &mut ArgAbi<'tcx, Ty<'tcx>>) {
    if ret.is_ignore() {
        return;
    }
    // What the Rust ABI chose does not matter, and neither a cast nor `make_indirect` can follow another choice.
    let integer = one_integer(ret.layout.size);
    if ret.layout.is_aggregate() {
        *ret = ArgAbi::new(ret.layout, |_, _| ArgAttributes::new());
        match integer {
            Some(integer) => ret.cast_to(integer),
            None => ret.make_indirect(),
        }
    } else if ret.is_indirect() && integer.is_some() {
        *ret = ArgAbi::new(ret.layout, |_, _| ArgAttributes::new());
    }
}

fn aggregate_size<'tcx>(arg: &ArgAbi<'tcx, Ty<'tcx>>) -> Option<Size> {
    (!arg.is_ignore() && arg.layout.is_aggregate()).then_some(arg.layout.size)
}

fn one_integer(size: Size) -> Option<Reg> {
    let bytes = size.bytes().next_power_of_two();
    (bytes <= 8).then(|| Reg { kind: RegKind::Integer, size: Size::from_bytes(bytes) })
}
