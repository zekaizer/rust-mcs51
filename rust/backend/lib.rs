//! The codegen backend `mcs51` of rustc: rustc's own LLVM backend, plus what it lacks for the 8051.
//!
//! An unmodified rustc loads this library because the target file names it (`default-codegen-backend`). It adds three
//! things and passes everything else on:
//!
//! - `target.cpp` registers a target for the triple `mcs51` with the LLVM inside rustc. That LLVM optimizes and writes
//!   bitcode; it never generates code for the 8051. Our `ld.lld`, which has the real backend, does that when it links.
//! - `abi.rs` answers how `extern "C"` passes its arguments, a question that stops rustc for an unknown architecture.
//! - `symbols.rs` gives functions and variables the names that they have in C.
//!
//! The interfaces used here are private to rustc. The library fits exactly the rustc it was built with, and rustc finds
//! it only under a file name that contains that version.
#![feature(rustc_private)]
#![warn(unreachable_pub)]

extern crate rustc_abi;
extern crate rustc_codegen_llvm;
extern crate rustc_codegen_ssa;
extern crate rustc_driver;
extern crate rustc_hir;
extern crate rustc_metadata;
extern crate rustc_middle;
extern crate rustc_session;
extern crate rustc_span;
extern crate rustc_structures;
extern crate rustc_target;

mod abi;
mod symbols;

use std::any::Any;
use std::sync::OnceLock;

use rustc_codegen_ssa::traits::CodegenBackend;
use rustc_codegen_ssa::{CompiledModules, CrateInfo, TargetConfig};
use rustc_metadata::EncodedMetadata;
use rustc_metadata::creader::MetadataLoaderDyn;
use rustc_middle::dep_graph::WorkProductMap;
use rustc_middle::ty::TyCtxt;
use rustc_middle::util::Providers;
use rustc_session::config::{OutputFilenames, OutputType, PrintRequest};
use rustc_session::{CodegenBackendInit, EarlySession, IncrCompSession, Session};
use rustc_structures::CrateType;

unsafe extern "C" {
    /// Registers the target. Returns false when the LLVM of the running rustc is not the one of `target.cpp`.
    fn mcs51_register_target() -> bool;
}

struct Mcs51Backend(Box<dyn CodegenBackend>);

/// The queries as rustc defines them. A query is a plain `fn`, so it cannot carry them itself.
static ORIGINAL: OnceLock<Providers> = OnceLock::new();

fn original() -> &'static Providers {
    ORIGINAL.get().expect("rustc calls `provide` before any query")
}

/// The entry point rustc looks up in the library.
#[unsafe(no_mangle)]
pub fn __rustc_codegen_backend() -> Box<dyn CodegenBackend> {
    // SAFETY: rustc calls this once, before it uses LLVM.
    if !unsafe { mcs51_register_target() } {
        eprintln!("error: the mcs51 codegen backend was built for another LLVM than the one of this rustc");
        std::process::exit(1);
    }
    Box::new(Mcs51Backend(rustc_codegen_llvm::LlvmCodegenBackend::new()))
}

// Every method of the trait has to be here, those with a default as well: a default would replace what LLVM does.
impl CodegenBackend for Mcs51Backend {
    fn provide(&self, providers: &mut Providers) {
        self.0.provide(providers);
        ORIGINAL.get_or_init(|| *providers);
        abi::provide(providers);
        symbols::provide(providers);
    }

    fn name(&self) -> &'static str {
        self.0.name()
    }
    fn init(&mut self, sess: &EarlySession) -> CodegenBackendInit {
        // Both would otherwise do nothing: the option gets as far as the bitcode, and the assembly file stays empty.
        if sess.opts.cg.target_cpu.as_ref().is_some_and(|cpu| cpu != "generic") {
            sess.dcx().fatal("this target has no `-Ctarget-cpu`: the profile of the chip, `mcs51.toml`, describes it");
        }
        if sess.opts.output_types.contains_key(&OutputType::Assembly) {
            sess.dcx().fatal("rustc cannot emit assembly for this target: ld.lld generates the machine code");
        }
        self.0.init(sess)
    }
    fn print(&self, req: &PrintRequest, out: &mut String, sess: &Session) {
        self.0.print(req, out, sess)
    }
    fn target_config(&self, sess: &EarlySession) -> TargetConfig {
        self.0.target_config(sess)
    }
    fn supported_crate_types(&self, sess: &Session) -> Vec<CrateType> {
        self.0.supported_crate_types(sess)
    }
    fn print_passes(&self) {
        self.0.print_passes()
    }
    fn print_version(&self) {
        self.0.print_version()
    }
    fn has_zstd(&self) -> bool {
        self.0.has_zstd()
    }
    fn has_mnemonic(&self, sess: &Session, mnemonic: &str) -> bool {
        self.0.has_mnemonic(sess, mnemonic)
    }
    fn metadata_loader(&self) -> Box<MetadataLoaderDyn> {
        self.0.metadata_loader()
    }
    fn target_cpu(&self, sess: &Session) -> String {
        self.0.target_cpu(sess)
    }
    fn codegen_crate<'tcx>(&self, tcx: TyCtxt<'tcx>) -> Box<dyn Any> {
        self.0.codegen_crate(tcx)
    }
    fn join_codegen(
        &self,
        ongoing_codegen: Box<dyn Any>,
        sess: &Session,
        incr_comp_session: Option<&IncrCompSession>,
        outputs: &OutputFilenames,
        crate_info: &CrateInfo,
    ) -> (CompiledModules, WorkProductMap) {
        self.0.join_codegen(ongoing_codegen, sess, incr_comp_session, outputs, crate_info)
    }
    fn print_pass_timings(&self) {
        self.0.print_pass_timings()
    }
    fn print_statistics(&self) {
        self.0.print_statistics()
    }
    fn print_statistics_json(&self) -> String {
        self.0.print_statistics_json()
    }
    fn link(
        &self,
        sess: &Session,
        compiled_modules: CompiledModules,
        crate_info: CrateInfo,
        metadata: EncodedMetadata,
        outputs: &OutputFilenames,
    ) {
        self.0.link(sess, compiled_modules, crate_info, metadata, outputs)
    }
}
