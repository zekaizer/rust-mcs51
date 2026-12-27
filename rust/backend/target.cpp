// A target for the triple `mcs51`, for the LLVM inside rustc.
//
// rustc needs the target of a crate to be registered: it compares the data layout, and the optimizer asks what an
// operation costs and which passes to add. That is all this file provides. A request for assembly or an object file
// fails; both come from `ld.lld`, which has the complete backend.
//
// That LLVM does not know the name mcs51 and calls the architecture unknown.
#include "MCS51PlainLocals.h"
#include "llvm-c/Core.h"
#include "llvm/Analysis/TargetTransformInfoImpl.h"
#include "llvm/Config/llvm-config.h"
#include "llvm/IR/Function.h"
#include "llvm/MC/MCSubtargetInfo.h"
#include "llvm/MC/TargetRegistry.h"
#include "llvm/Passes/PassBuilder.h"
#include "llvm/Target/TargetMachine.h"

using namespace llvm;

namespace {

// The same text as in target.json and in the backend of our LLVM. rustc compares it with the former, ld.lld with the
// latter.
constexpr const char *Layout = MCS51_DATA_LAYOUT;

// A chip is described by its profile, so there are no CPU names and no features to choose from.
MCSubtargetInfo *createSubtargetInfo(const Triple &TT, StringRef CPU, StringRef FS) {
  StringRef Name = CPU == "generic" ? "" : CPU;
  return new MCSubtargetInfo(TT, Name, Name, FS, StringTable(""), {}, {}, nullptr, nullptr, nullptr, nullptr, nullptr,
                             nullptr, nullptr);
}

// The costs of the backend in our LLVM (`MCS51TargetTransformInfo.h`). Without them this optimizer takes a
// multiplication of 32 bits for as cheap as one instruction, and unrolls and inlines what then only gets larger.
class MCS51Costs final : public TargetTransformInfoImplCRTPBase<MCS51Costs> {
  using Base = TargetTransformInfoImplCRTPBase<MCS51Costs>;
  using Operand = TTI::OperandValueInfo;
  static constexpr Operand Any = {TTI::OK_AnyValue, TTI::OP_None};
  bool MinSize;

  static unsigned bytes(Type *Ty) {
    Type *Scalar = Ty->getScalarType();
    return Scalar->isIntegerTy() ? divideCeil(Scalar->getIntegerBitWidth(), 8) : 1;
  }

public:
  explicit MCS51Costs(const Function &F) : Base(F.getDataLayout()), MinSize(F.hasMinSize()) {}

  unsigned getInliningThresholdMultiplier() const override { return MinSize ? 0 : 1; }

  // Without this the optimizer splits a remainder next to a division into a multiplication and a subtraction.
  bool hasDivRemOp(Type *Ty, bool IsSigned) const override {
    return !IsSigned && (Ty->isIntegerTy(16) || Ty->isIntegerTy(32));
  }

  InstructionCost getArithmeticInstrCost(unsigned Opcode, Type *Ty, TTI::TargetCostKind Kind, Operand Op1 = Any,
                                         Operand Op2 = Any, ArrayRef<const Value *> Args = {},
                                         const Instruction *CxtI = nullptr) const override {
    InstructionCost Cost = Base::getArithmeticInstrCost(Opcode, Ty, Kind, Op1, Op2, Args, CxtI);
    unsigned Bytes = bytes(Ty);
    bool Quadratic = Instruction::isShift(Opcode) || Instruction::isIntDivRem(Opcode) || Opcode == Instruction::Mul;
    return Cost * Bytes * (Quadratic ? Bytes : 1);
  }

  InstructionCost getMemoryOpCost(unsigned Opcode, Type *Ty, Align Alignment, unsigned AS, TTI::TargetCostKind Kind,
                                  Operand Op = Any, const Instruction *I = nullptr) const override {
    return Base::getMemoryOpCost(Opcode, Ty, Alignment, AS, Kind, Op, I) * bytes(Ty);
  }
};

// The functions of `rt/mcs51/intrinsics.ll` put arguments into instructions, which works only with constants. This
// optimizer sees declarations. It would make one call out of the arms of `match n { 0 => P1.read(), _ => P2.read() }`,
// with an address that the program computes. Every call has to be there when linking.
struct KeepCallsPass : PassInfoMixin<KeepCallsPass> {
  static bool isRequired() { return true; }

  PreservedAnalyses run(Module &M, ModuleAnalysisManager &) {
    for (Function &F : M)
      if (F.getName().starts_with("__mcs51_"))
        F.addFnAttr(Attribute::NoMerge);
    return PreservedAnalyses::none();
  }
};

class MCS51TargetMachine final : public TargetMachine {
public:
  MCS51TargetMachine(const Target &T, const Triple &TT, StringRef CPU, StringRef FS, const TargetOptions &Options,
                     std::optional<Reloc::Model>, std::optional<CodeModel::Model>, CodeGenOptLevel Level, bool)
      : TargetMachine(T, Layout, TT, CPU, FS, Options) {
    OptLevel = Level;
    STI.reset(createSubtargetInfo(TT, CPU, FS));
  }

  TargetTransformInfo getTargetTransformInfo(const Function &F) const override {
    return TargetTransformInfo(std::make_unique<MCS51Costs>(F));
  }

  // Without MCS51PlainLocalsPass, a write to byte 300 of a local goes to byte 44. The header, from our LLVM, says why.
  void registerPassBuilderCallbacks(PassBuilder &PB) override {
    PB.registerPipelineStartEPCallback([](ModulePassManager &MPM, OptimizationLevel) {
      MPM.addPass(createModuleToFunctionPassAdaptor(MCS51PlainLocalsPass()));
      MPM.addPass(KeepCallsPass());
    });
  }
};

} // namespace

extern "C" bool mcs51_register_target() {
  unsigned Major, Minor, Patch;
  LLVMGetVersion(&Major, &Minor, &Patch);
  // LLVM keeps its C++ interface unchanged within a minor version.
  if (Major != LLVM_VERSION_MAJOR || Minor != LLVM_VERSION_MINOR)
    return false;
  static Target MCS51;
  RegisterTarget<Triple::UnknownArch> Name(MCS51, "mcs51", "8051 (MCS-51)", "MCS51");
  RegisterTargetMachine<MCS51TargetMachine> Machine(MCS51);
  TargetRegistry::RegisterMCSubtargetInfo(MCS51, createSubtargetInfo);
  return true;
}
