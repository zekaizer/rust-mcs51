//! How `extern "C"` passes arguments and results on the 8051.
//!
//! The backend in LLVM assigns the registers. What rustc has to decide is the shape of each value in the LLVM IR:
//!
//! | Value                              | Argument                          | Result                            |
//! |------------------------------------|-----------------------------------|-----------------------------------|
//! | scalar of at most 8 bytes          | as it is                          | as it is                          |
//! | struct or union of at most 8 bytes | one integer of 1, 2, 4 or 8 bytes | the same integer                  |
//! | larger struct or union             | 16-bit words                      | through a pointer, passed first   |
//! | no size                            | not passed                        | nothing                           |
//!
//! An integer or a last word that is larger than its part of the struct has it in the low bytes; the rest is undefined.
//!
//! The clang of our LLVM fork decides the same for everything of at most 8 bytes. It passes the fields of a larger
//! struct one by one and returns it in internal RAM, so such a struct must not cross between Rust and that clang.
//!
//! rustc keeps these rules per architecture in `rustc_target`, which cannot be extended from outside and panics for an
//! architecture it does not know. So the two queries that describe a call are replaced. For Rust's own ABIs they
//! return the original answer. For any other they ask the original query about the same signature as `extern "Rust"`
//! and correct what is different there: aggregates, and scalars of 8 bytes, which Rust returns through a pointer.

use std::sync::OnceLock;

use rustc_abi::{CanonAbi, ExternAbi, Reg, RegKind, Size};
use rustc_middle::ty::layout::FnAbiError;
use rustc_middle::ty::{self, Ty, TyCtxt};
use rustc_middle::util::Providers;
use rustc_target::callconv::{ArgAbi, ArgAttributes, FnAbi, Uniform};

type Answer<'tcx> = Result<&'tcx FnAbi<'tcx, Ty<'tcx>>, &'tcx FnAbiError<'tcx>>;
type ExtraArgs<'tcx> = &'tcx ty::List<Ty<'tcx>>;
type OfFnPtr<'tcx> = ty::PseudoCanonicalInput<'tcx, (ty::PolyFnSig<'tcx>, ExtraArgs<'tcx>)>;
type OfInstance<'tcx> = ty::PseudoCanonicalInput<'tcx, (ty::Instance<'tcx>, ExtraArgs<'tcx>)>;

/// The queries as rustc defines them. A query is a plain `fn`, so it cannot carry them itself.
static ORIGINAL: OnceLock<Providers> = OnceLock::new();

fn original() -> &'static Providers {
    ORIGINAL.get().expect("rustc calls `provide` before any query")
}

pub(crate) fn provide(providers: &mut Providers) {
    ORIGINAL.get_or_init(|| *providers);
    providers.queries.fn_abi_of_fn_ptr = fn_abi_of_fn_ptr;
    providers.queries.fn_abi_of_instance_no_deduced_attrs = fn_abi_of_instance;
}

fn fn_abi_of_fn_ptr<'tcx>(tcx: TyCtxt<'tcx>, query: OfFnPtr<'tcx>) -> Answer<'tcx> {
    let (sig, extra_args) = query.value;
    if sig.abi().is_rustic_abi() {
        return (original().queries.fn_abi_of_fn_ptr)(tcx, query);
    }
    let as_rust = sig.map_bound(|mut sig| {
        sig.fn_sig_kind = sig.fn_sig_kind.set_abi(ExternAbi::Rust);
        sig
    });
    let abi = (original().queries.fn_abi_of_fn_ptr)(tcx, query.typing_env.as_query_input((as_rust, extra_args)))?;
    let mut abi = abi.clone();
    abi.conv = CanonAbi::C;
    lower_result(&mut abi.ret);
    abi.args.iter_mut().for_each(lower_argument);
    Ok(tcx.arena.alloc(abi))
}

fn fn_abi_of_instance<'tcx>(tcx: TyCtxt<'tcx>, query: OfInstance<'tcx>) -> Answer<'tcx> {
    let (instance, extra_args) = query.value;
    let ty = instance.ty(tcx, query.typing_env);
    // Closures and coroutines have no ABI of their own to choose.
    if let ty::FnDef(..) = ty.kind()
        && let sig = ty.fn_sig(tcx)
        && !sig.abi().is_rustic_abi()
    {
        return tcx.fn_abi_of_fn_ptr(query.typing_env.as_query_input((sig, extra_args)));
    }
    (original().queries.fn_abi_of_instance_no_deduced_attrs)(tcx, query)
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
