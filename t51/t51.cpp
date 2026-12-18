// t51: naive LLVM IR -> 8051 (sdas8051 syntax) code generator, PoC.
//
// Model:
//  - Every SSA value, argument and phi temporary gets a static slot in DATA
//    (direct addressing). Functions are non-reentrant (no recursion check yet).
//  - All pointers are 16-bit XDATA addresses; loads/stores use MOVX @DPTR.
//  - Globals live in XDATA and are initialized by the emitted _rs_init.
//  - Calls pass arguments by writing the callee's argument slots.
//  - Anything outside the supported subset aborts with a message.

#include "llvm/Analysis/ValueTracking.h"
#include "llvm/Config/llvm-config.h"
#include "llvm/IR/CFG.h"
#include "llvm/IR/Constants.h"
#include "llvm/IR/DataLayout.h"
#include "llvm/IR/GetElementPtrTypeIterator.h"
#include "llvm/IR/Instructions.h"
#include "llvm/IR/IntrinsicInst.h"
#include "llvm/IR/LLVMContext.h"
#include "llvm/IR/Module.h"
#include "llvm/IR/Operator.h"
#include "llvm/IR/IRBuilder.h"
#include "llvm/IR/InlineAsm.h"
#include "llvm/Passes/PassBuilder.h"
#include "llvm/Transforms/Scalar/Scalarizer.h"
#include "llvm/IRReader/IRReader.h"
#include "llvm/Linker/Linker.h"
#include "llvm/Support/SourceMgr.h"
#include "llvm/Support/raw_ostream.h"

#include <cstdio>
#include <algorithm>
#include <functional>
#include <set>
#include <cstdlib>
#include <map>
#include <string>
#include <vector>

using namespace llvm;

[[noreturn]] static void die(const std::string &msg, const Value *V = nullptr)
{
    errs() << "t51: " << msg;
    if (V)
        errs() << ": " << *V;
    errs() << "\n";
    exit(1);
}

struct Gen {
    Module &M;
    const DataLayout &DL;
    std::string text;

    std::map<const Value *, std::string> slot;
    std::map<const Value *, unsigned> slotSize;
    std::map<const PHINode *, std::string> phiTmp;
    std::map<const Function *, std::string> fname, fret;
    std::map<const BasicBlock *, std::string> blab;
    std::map<const GlobalVariable *, std::string> gname;
    std::map<const AllocaInst *, std::string> aname;
    std::set<const GlobalVariable *> inCode; // constant globals read with MOVC
    unsigned codeWin = 0; // -code-window: pointers >= this address refer to CODE

    // Address space of the memory P points into: 0 XDATA, 1 CODE, 2 decided at run time.
    int space(const Value *P)
    {
        const Value *U = getUnderlyingObject(P);
        if (auto *G = dyn_cast<GlobalVariable>(U))
            return inCode.count(G) ? 1 : 0;
        if (isa<AllocaInst>(U) || isa<ConstantPointerNull>(U) || isa<ConstantInt>(U))
            return 0;
        if (auto *CE = dyn_cast<ConstantExpr>(U))
            if (CE->getOpcode() == Instruction::IntToPtr)
                return 0; // fixed addresses (MMIO, mailboxes) are XDATA
        return codeWin ? 2 : 0;
    }
    // After the pointer is in DPTR (or r3 holds its high byte): jump to `code` if it
    // points into the CODE window.
    void branchIfCode(const std::string &hiReg, const std::string &code)
    {
        std::string x = nl();
        E("mov a," + hiReg);
        E("clr c");
        E("subb a," + imm(codeWin >> 8));
        E("jc " + x);
        E("ljmp " + code);
        L(x);
    }
    std::string rodata;

    // A constant global can live in CODE when every use, through address
    // arithmetic, ends in a load (it never escapes as a generic pointer).
    static bool onlyLoaded(const Value *V)
    {
        for (const User *U : V->users()) {
            if (auto *LI = dyn_cast<LoadInst>(U)) {
                if (LI->getPointerOperand() != V)
                    return false;
                continue;
            }
            if (isa<GEPOperator>(U) || isa<BitCastOperator>(U)) {
                if (cast<Operator>(U)->getOperand(0) != V || !onlyLoaded(U))
                    return false;
                continue;
            }
            return false;
        }
        return true;
    }
    std::vector<std::pair<std::string, unsigned>> xseg;
    unsigned uniq = 0;

    std::set<std::string> demote; // functions whose whole frame lives in XDATA
    unsigned dataTotal = 0;
    Gen(Module &M, const std::set<std::string> &dm) : M(M), DL(M.getDataLayout()), demote(dm) {}

    void E(const std::string &s) { text += "\t" + s + "\n"; }
    void L(const std::string &s) { text += s + ":\n"; }
    std::string nl() { return "L" + std::to_string(uniq++); }

    unsigned sz(Type *T)
    {
        if (T->isIntegerTy())
            return (T->getIntegerBitWidth() + 7) / 8;
        if (T->isPointerTy())
            return 2;
        if (auto *VT = dyn_cast<FixedVectorType>(T)) {
            if (VT->getElementType()->isIntegerTy(1))
                die("vector of i1");
            return (unsigned)DL.getTypeAllocSize(T);
        }
        if (T->isFloatTy())
            return 4;
        if (T->isDoubleTy())
            return 8;
        std::string s;
        raw_string_ostream os(s);
        T->print(os);
        die("unsupported type " + s);
    }

    // Instruction-local scratch: shared by all instructions (none of them
    // makes a call while using it), reset at every instruction.
    unsigned scrOff = 0, scrMax = 0, nScr = 0;
    std::vector<std::pair<std::string, std::string>> equs;
    std::string newSlot(unsigned n)
    {
        std::string l = "S" + std::to_string(nScr++);
        equs.push_back({l, "SCR+" + std::to_string(scrOff)});
        scrOff += n;
        scrMax = std::max(scrMax, scrOff);
        return l;
    }

    // Static frames: a function's slots sit at frameOff[F] inside FRM, and
    // functions that can be live at the same time never overlap (call DAG).
    const Function *curF = nullptr;
    std::map<const Function *, unsigned> frameSize, frameOff;
    std::vector<std::tuple<std::string, const Function *, unsigned>> fslots;
    // Values wider than SMALL bytes live in an XDATA frame (XFRM) and are
    // staged through DATA scratch around the instructions that use them.
    static const unsigned SMALL = 4;
    std::map<const Function *, unsigned> xframeSize, xframeOff;
    std::vector<std::tuple<std::string, const Function *, unsigned>> xfslots;
    std::set<std::string> xlabels;
    std::string fnSlot(unsigned n)
    {
        if (n > SMALL || demote.count(curF->getName().str())) {
            std::string l = "W" + std::to_string(xfslots.size());
            xfslots.push_back({l, curF, xframeSize[curF]});
            xframeSize[curF] += n;
            xlabels.insert(l);
            return l;
        }
        std::string l = "V" + std::to_string(fslots.size());
        fslots.push_back({l, curF, frameSize[curF]});
        frameSize[curF] += n;
        return l;
    }
    bool xl(const std::string &l) const { return xlabels.count(l) != 0; }
    bool isX(const Value *V) const
    {
        auto it = slot.find(V);
        return it != slot.end() && xl(it->second);
    }

    void giveSlot(const Value *V)
    {
        unsigned n = sz(V->getType());
        slot[V] = fnSlot(n);
        slotSize[V] = n;
    }

    // Possible targets of a call: the callee, or for an indirect call every
    // address-taken function of the same type.
    std::vector<const Function *> targets(const CallBase *CB)
    {
        std::vector<const Function *> r;
        if (const Function *G = CB->getCalledFunction()) {
            if (!G->isDeclaration())
                r.push_back(G);
            return r;
        }
        for (const Function &G : M)
            if (!G.isDeclaration() && G.hasAddressTaken() &&
                G.getFunctionType() == CB->getFunctionType())
                r.push_back(&G);
        return r;
    }

    unsigned sccSize(std::map<const Function *, unsigned> &size, const Function *F)
    {
        unsigned m = 0;
        for (auto &kv : size)
            if (sccId.at(kv.first) == sccId.at(F))
                m = std::max(m, kv.second);
        return m;
    }

    unsigned layoutDomain(std::map<const Function *, unsigned> &size,
                          std::map<const Function *, unsigned> &off)
    {
        for (bool changed = true; changed;) {
            changed = false;
            for (const Function &F : M) {
                if (F.isDeclaration())
                    continue;
                for (const BasicBlock &BB : F)
                    for (const Instruction &I : BB)
                        if (auto *CB = dyn_cast<CallBase>(&I))
                            for (const Function *G : targets(CB)) {
                                if (sccId.at(G) == sccId.at(&F))
                                    continue;
                                unsigned want = off[&F] + sccSize(size, &F);
                                if (off[G] < want) {
                                    off[G] = want;
                                    changed = true;
                                }
                            }
            }
            for (const Function &F : M) // members of an SCC share one base
                for (const Function &G : M)
                    if (!F.isDeclaration() && !G.isDeclaration() &&
                        sccId.at(&F) == sccId.at(&G) && off[&G] < off[&F]) {
                        off[&G] = off[&F];
                        changed = true;
                    }
        }
        unsigned total = 0;
        for (auto &kv : size)
            total = std::max(total, off[kv.first] + kv.second);
        return total;
    }
    unsigned layoutFrames() { return layoutDomain(frameSize, frameOff); }

    static std::string at(const std::string &l, unsigned k)
    {
        return k ? "(" + l + "+" + std::to_string(k) + ")" : l;
    }

    static std::string imm(unsigned b)
    {
        char buf[8];
        snprintf(buf, sizeof(buf), "#0x%02X", b & 0xFF);
        return buf;
    }

    // Symbol and constant offset of a constant address expression, if any.
    bool symOf(const Value *V, std::string &sym, int64_t &off)
    {
        V = V->stripPointerCasts();
        if (auto *G = dyn_cast<GlobalVariable>(V)) {
            sym = gname.at(G);
            off = 0;
            return true;
        }
        if (auto *F = dyn_cast<Function>(V)) {
            if (F->isDeclaration())
                die("address of external function", F);
            sym = fname.at(F) + "_ind";
            off = 0;
            return true;
        }
        if (auto *A = dyn_cast<AllocaInst>(V)) {
            if (dynAlloca.count(A))
                return false;
            sym = aname.at(A);
            off = 0;
            return true;
        }
        if (auto *GEP = dyn_cast<GEPOperator>(V)) {
            if (!isa<Constant>(V))
                return false;
            APInt a(DL.getIndexTypeSizeInBits(GEP->getType()), 0);
            if (!GEP->accumulateConstantOffset(DL, a))
                return false;
            if (!symOf(GEP->getPointerOperand(), sym, off))
                return false;
            off += a.getSExtValue();
            return true;
        }
        return false;
    }

    // Operand text for byte k of V, usable as a source in mov/add/subb/anl/...
    std::string B(const Value *V, unsigned k)
    {
        if (auto *CI = dyn_cast<ConstantInt>(V)) {
            const APInt &a = CI->getValue();
            unsigned bw = a.getBitWidth();
            if (8 * k >= bw)
                return "#0x00";
            return imm((unsigned)a.extractBitsAsZExtValue(std::min(8u, bw - 8 * k), 8 * k));
        }
        if (auto *CF = dyn_cast<ConstantFP>(V)) {
            APInt a = CF->getValueAPF().bitcastToAPInt();
            unsigned bw = a.getBitWidth();
            if (8 * k >= bw)
                return "#0x00";
            return imm((unsigned)a.extractBitsAsZExtValue(8, 8 * k));
        }
        if (isa<ConstantPointerNull>(V) || isa<UndefValue>(V) || isa<PoisonValue>(V) ||
            isa<ConstantAggregateZero>(V))
            return "#0x00";
        if (isa<ConstantDataVector>(V) || isa<ConstantVector>(V)) {
            unsigned n = sz(V->getType());
            std::vector<std::string> bytes(n, "#0x00");
            serialize(cast<Constant>(V), bytes, 0);
            return k < n ? bytes[k] : "#0x00";
        }
        if (auto *CE = dyn_cast<ConstantExpr>(V)) {
            if (CE->getOpcode() == Instruction::IntToPtr)
                return B(CE->getOperand(0), k);
        }
        std::string sym;
        int64_t off;
        if ((isa<Constant>(V) || (isa<AllocaInst>(V) && !dynAlloca.count(cast<AllocaInst>(V)))) &&
            symOf(V, sym, off)) {
            std::string e = off ? "(" + sym + "+" + std::to_string(off) + ")" : sym;
            if (k == 0)
                return "#<" + e;
            if (k == 1)
                return "#>" + e;
            return "#0x00";
        }
        auto it = slot.find(V);
        if (it == slot.end())
            die("no slot for value", V);
        if (xl(it->second))
            die("internal: XDATA value used without staging", V);
        if (k < slotSize[V])
            return at(it->second, k);
        return "#0x00";
    }

    std::string D(const Value *V, unsigned k) { return at(slot.at(V), k); }

    // Byte k of src into A (src: XDATA label, or operand text provider).
    void copyTo(const std::string &dst, unsigned n, const Value *src)
    {
        if (isX(src)) {
            unsigned sn = slotSize[src], m = std::min(sn, n);
            copyLabel(dst, slot.at(src), m);
            for (unsigned k = m; k < n; k++) {
                E("clr a");
                putA(dst, k);
            }
            return;
        }
        if (n > SMALL && slotted(src) && slot.count(src) && slotSize[src] >= n) {
            copyLabel(dst, slot.at(src), n);
            return;
        }
        if (xl(dst)) {
            E("mov dptr,#" + dst);
            for (unsigned k = 0; k < n; k++) {
                if (k)
                    E("inc dptr");
                E("mov a," + B(src, k));
                E("movx @dptr,a");
            }
            return;
        }
        for (unsigned k = 0; k < n; k++)
            E("mov " + at(dst, k) + "," + B(src, k));
    }

    void putA(const std::string &dst, unsigned k)
    {
        if (xl(dst)) {
            E("mov dptr,#" + at(dst, k));
            E("movx @dptr,a");
        } else {
            E("mov " + at(dst, k) + ",a");
        }
    }

    // Wide copies go through loop helpers (r0/r1/r2-r5/r7, DPTR clobbered);
    // inside a helper loop that uses r7 pass helpers = false.
    void copyLabel(const std::string &dst, const std::string &src, unsigned n,
                   bool helpers = true)
    {
        bool dx = xl(dst), sx = xl(src);
        if (helpers && n > SMALL) {
            if (!dx && !sx) {
                E("mov r0,#" + dst);
                E("mov r1,#" + src);
                E("mov r7,#" + std::to_string(n));
                callW("cpd");
            } else if (sx && !dx) {
                E("mov dptr,#" + src);
                E("mov r0,#" + dst);
                E("mov r7,#" + std::to_string(n));
                callW("ldx");
            } else if (dx && !sx) {
                E("mov r0,#" + src);
                E("mov dptr,#" + dst);
                E("mov r7,#" + std::to_string(n));
                callW("stx");
            } else {
                E("mov r2,#<" + src);
                E("mov r3,#>" + src);
                E("mov r4,#<" + dst);
                E("mov r5,#>" + dst);
                E("mov r7,#" + std::to_string(n));
                callW("cpx");
            }
            return;
        }
        if (!dx && !sx) {
            for (unsigned k = 0; k < n; k++)
                E("mov " + at(dst, k) + "," + at(src, k));
            return;
        }
        if (sx && !dx) {
            E("mov dptr,#" + src);
            for (unsigned k = 0; k < n; k++) {
                if (k)
                    E("inc dptr");
                E("movx a,@dptr");
                E("mov " + at(dst, k) + ",a");
            }
            return;
        }
        if (dx && !sx) {
            E("mov dptr,#" + dst);
            for (unsigned k = 0; k < n; k++) {
                if (k)
                    E("inc dptr");
                E("mov a," + at(src, k));
                E("movx @dptr,a");
            }
            return;
        }
        for (unsigned k = 0; k < n; k++) {
            E("mov dptr,#" + at(src, k));
            E("movx a,@dptr");
            E("mov dptr,#" + at(dst, k));
            E("movx @dptr,a");
        }
    }

    // dst = src <op> amt for a constant shift amount.
    void shift(const std::string &dst, unsigned n, const Value *src, unsigned amt,
               unsigned op)
    {
        unsigned bytes = amt / 8, bits = amt % 8;
        bool fillSign = op == Instruction::AShr;
        if (fillSign) {
            E("mov a," + B(src, n - 1));
            E("rlc a");
            E("clr a");
            E("subb a,#0x00");
            E("mov b,a");
        }
        for (unsigned k = 0; k < n; k++) {
            std::string s;
            if (op == Instruction::Shl)
                s = k >= bytes ? B(src, k - bytes) : "#0x00";
            else if (k + bytes < n)
                s = B(src, k + bytes);
            else
                s = fillSign ? "b" : "#0x00";
            E("mov " + at(dst, k) + "," + s);
        }
        if (n > SMALL && bits) {
            E("mov r0,#" + dst);
            E("mov r7,#" + std::to_string(n));
            E("mov r6,#" + std::to_string(bits));
            callW(op == Instruction::Shl ? "shln" : op == Instruction::LShr ? "lshrn" : "ashrn");
            return;
        }
        for (unsigned i = 0; i < bits; i++) {
            if (op == Instruction::Shl) {
                E("clr c");
                for (unsigned k = 0; k < n; k++) {
                    E("mov a," + at(dst, k));
                    E("rlc a");
                    E("mov " + at(dst, k) + ",a");
                }
            } else {
                if (fillSign) {
                    E("mov a," + at(dst, n - 1));
                    E("mov c,acc.7");
                } else {
                    E("clr c");
                }
                for (unsigned k = n; k-- > 0;) {
                    E("mov a," + at(dst, k));
                    E("rrc a");
                    E("mov " + at(dst, k) + ",a");
                }
            }
        }
    }

    // Carry := (X != Y).
    void neToCarry(const Value *X, const Value *Y, unsigned n)
    {
        E("mov b,#0x00");
        for (unsigned k = 0; k < n; k++) {
            E("mov a," + B(X, k));
            E("xrl a," + B(Y, k));
            E("orl b,a");
        }
        E("mov a,b");
        E("add a,#0xFF");
    }

    // Carry := X < Y (unsigned, or signed when sgn).
    void ltToCarry(const Value *X, const Value *Y, unsigned n, bool sgn)
    {
        E("clr c");
        for (unsigned k = 0; k < n; k++) {
            if (sgn && k == n - 1) {
                E("mov a," + B(Y, k));
                E("xrl a,#0x80");
                E("mov r7,a");
                E("mov a," + B(X, k));
                E("xrl a,#0x80");
                E("subb a,r7");
            } else {
                E("mov a," + B(X, k));
                E("subb a," + B(Y, k));
            }
        }
    }

    void cmpToCarry(CmpInst::Predicate P, const Value *X, const Value *Y)
    {
        unsigned n = sz(X->getType());
        if (n > SMALL) {
            std::string x = addrOf(X, n), y = addrOf(Y, n);
            bool swap = P == CmpInst::ICMP_UGT || P == CmpInst::ICMP_ULE ||
                        P == CmpInst::ICMP_SGT || P == CmpInst::ICMP_SLE;
            bool inv = P == CmpInst::ICMP_EQ || P == CmpInst::ICMP_UGE ||
                       P == CmpInst::ICMP_ULE || P == CmpInst::ICMP_SGE ||
                       P == CmpInst::ICMP_SLE;
            if (P == CmpInst::ICMP_EQ || P == CmpInst::ICMP_NE) {
                wideOp("eqn", x, y, n);
                E("add a,#0xFF");
            } else {
                if (swap)
                    std::swap(x, y);
                bool sgn = CmpInst::isSigned(P);
                wideOp("cmpn", x, y, sgn ? n - 1 : n);
                if (sgn) {
                    E("mov a," + at(y, n - 1));
                    E("xrl a,#0x80");
                    E("mov r7,a");
                    E("mov a," + at(x, n - 1));
                    E("xrl a,#0x80");
                    E("subb a,r7");
                }
            }
            if (inv)
                E("cpl c");
            return;
        }
        switch (P) {
        case CmpInst::ICMP_EQ: neToCarry(X, Y, n); E("cpl c"); break;
        case CmpInst::ICMP_NE: neToCarry(X, Y, n); break;
        case CmpInst::ICMP_ULT: ltToCarry(X, Y, n, false); break;
        case CmpInst::ICMP_UGE: ltToCarry(X, Y, n, false); E("cpl c"); break;
        case CmpInst::ICMP_UGT: ltToCarry(Y, X, n, false); break;
        case CmpInst::ICMP_ULE: ltToCarry(Y, X, n, false); E("cpl c"); break;
        case CmpInst::ICMP_SLT: ltToCarry(X, Y, n, true); break;
        case CmpInst::ICMP_SGE: ltToCarry(X, Y, n, true); E("cpl c"); break;
        case CmpInst::ICMP_SGT: ltToCarry(Y, X, n, true); break;
        case CmpInst::ICMP_SLE: ltToCarry(Y, X, n, true); E("cpl c"); break;
        default: die("unsupported icmp predicate");
        }
    }

    void loadDptr(const Value *P)
    {
        if (isX(P)) { // pointer value living in an XDATA frame
            E("mov dptr,#" + slot.at(P));
            E("movx a,@dptr");
            E("mov b,a");
            E("inc dptr");
            E("movx a,@dptr");
            E("mov dph,a");
            E("mov dpl,b");
            return;
        }
        E("mov dpl," + B(P, 0));
        E("mov dph," + B(P, 1));
    }

    // Byte 0 of V into A (V may live in XDATA).
    void byte0ToA(const Value *V)
    {
        if (isX(V)) {
            E("mov dptr,#" + slot.at(V));
            E("movx a,@dptr");
        } else {
            E("mov a," + B(V, 0));
        }
    }

    // --- wide-value loop helpers (operate on DATA via @r0/@r1) ---
    std::set<std::string> wh;
    void callW(const std::string &h)
    {
        E("lcall __t51_" + h);
        wh.insert(h);
    }
    // DATA address holding V's n bytes (materialized in scratch if needed).
    std::string addrOf(const Value *V, unsigned n)
    {
        if (slotted(V) && slot.count(V) && !xl(slot[V]) && slotSize[V] >= n)
            return slot[V];
        std::string t = newSlot(n);
        copyTo(t, n, V);
        return t;
    }
    void wideOp(const std::string &h, const std::string &d, const std::string &b, unsigned n)
    {
        E("mov r0,#" + d);
        E("mov r1,#" + b);
        E("mov r7,#" + std::to_string(n));
        callW(h);
    }
    void emitWideHelpers()
    {
        auto loop2 = [&](const std::string &name, std::vector<std::string> pre,
                         std::vector<std::string> body, std::vector<std::string> post) {
            std::string l = nl();
            L("__t51_" + name);
            for (auto &x : pre)
                E(x);
            L(l);
            for (auto &x : body)
                E(x);
            E("djnz r7," + l);
            for (auto &x : post)
                E(x);
            E("ret");
        };
        for (const std::string &h : wh) {
            if (h == "ldx")
                loop2(h, {}, {"movx a,@dptr", "mov @r0,a", "inc dptr", "inc r0"}, {});
            else if (h == "stx")
                loop2(h, {}, {"mov a,@r0", "movx @dptr,a", "inc dptr", "inc r0"}, {});
            else if (h == "cpd")
                loop2(h, {}, {"mov a,@r1", "mov @r0,a", "inc r0", "inc r1"}, {});
            else if (h == "cpx")
                loop2(h, {},
                      {"mov dpl,r2", "mov dph,r3", "movx a,@dptr", "inc dptr", "mov r2,dpl",
                       "mov r3,dph", "mov dpl,r4", "mov dph,r5", "movx @dptr,a", "inc dptr",
                       "mov r4,dpl", "mov r5,dph"},
                      {});
            else if (h == "addn" || h == "subn")
                loop2(h, {"clr c"},
                      {"mov a,@r0", std::string(h == "addn" ? "addc" : "subb") + " a,@r1",
                       "mov @r0,a", "inc r0", "inc r1"},
                      {});
            else if (h == "andn" || h == "orn" || h == "xorn")
                loop2(h, {},
                      {"mov a,@r1",
                       std::string(h == "andn" ? "anl" : h == "orn" ? "orl" : "xrl") + " a,@r0",
                       "mov @r0,a", "inc r0", "inc r1"},
                      {});
            else if (h == "cmpn")
                loop2(h, {"clr c"}, {"mov a,@r0", "subb a,@r1", "inc r0", "inc r1"}, {});
            else if (h == "eqn")
                loop2(h, {"clr a", "mov r6,a"},
                      {"mov a,@r0", "xrl a,@r1", "orl a,r6", "mov r6,a", "inc r0", "inc r1"},
                      {"mov a,r6"});
            else { // shln / lshrn / ashrn : r0 base, r7 n, r6 bit count
                std::string ob = nl(), ib = nl(), dn = nl();
                L("__t51_" + h);
                E("mov a,r6");
                E("jz " + dn);
                L(ob);
                if (h == "shln") {
                    E("mov a,r0");
                    E("mov r1,a");
                } else {
                    E("mov a,r0");
                    E("add a,r7");
                    E("dec a");
                    E("mov r1,a");
                }
                E("mov a,r7");
                E("mov r5,a");
                if (h == "ashrn") {
                    E("mov a,@r1");
                    E("mov c,acc.7");
                } else {
                    E("clr c");
                }
                L(ib);
                E("mov a,@r1");
                E(h == "shln" ? "rlc a" : "rrc a");
                E("mov @r1,a");
                E(h == "shln" ? "inc r1" : "dec r1");
                E("djnz r5," + ib);
                E("djnz r6," + ob);
                L(dn);
                E("ret");
            }
        }
    }

    // --- multi-byte helpers on DATA labels ---
    void zero(const std::string &l, unsigned n)
    {
        for (unsigned k = 0; k < n; k++)
            E("mov " + at(l, k) + ",#0x00");
    }
    void negate(const std::string &l, unsigned n)
    {
        E("clr c");
        for (unsigned k = 0; k < n; k++) {
            E("clr a");
            E("subb a," + at(l, k));
            E("mov " + at(l, k) + ",a");
        }
    }
    void addLabel(const std::string &d, const std::string &s, unsigned n)
    {
        for (unsigned k = 0; k < n; k++) {
            E("mov a," + at(d, k));
            E(std::string(k ? "addc" : "add") + " a," + at(s, k));
            E("mov " + at(d, k) + ",a");
        }
    }
    void shl1(const std::string &l, unsigned n)
    {
        E("clr c");
        for (unsigned k = 0; k < n; k++) {
            E("mov a," + at(l, k));
            E("rlc a");
            E("mov " + at(l, k) + ",a");
        }
    }
    void shr1(const std::string &l, unsigned n, bool arith)
    {
        if (arith) {
            E("mov a," + at(l, n - 1));
            E("mov c,acc.7");
        } else {
            E("clr c");
        }
        for (unsigned k = n; k-- > 0;) {
            E("mov a," + at(l, k));
            E("rrc a");
            E("mov " + at(l, k) + ",a");
        }
    }
    // Range-safe "djnz r7, loop".
    void loopBack(const std::string &loop)
    {
        std::string a = nl(), d = nl();
        E("djnz r7," + a);
        E("sjmp " + d);
        L(a);
        E("ljmp " + loop);
        L(d);
    }

    // dst = X * Y (truncated to n bytes), shift-and-add.
    // Runtime helpers (emitted once per width): operands in RTA/RTB,
    // product/remainder in RTP, quotient in RTA, temp RTT. Use r6/r7 only.
    std::set<std::pair<char, unsigned>> need;
    unsigned rtN = 0;
    static std::string helperName(char k, unsigned n)
    {
        static const std::map<char, std::string> nm = {
            {'m', "mul"}, {'d', "udiv"}, {'l', "shl"}, {'r', "lshr"}, {'a', "ashr"}};
        return "__t51_" + nm.at(k) + std::to_string(n);
    }
    void needHelper(char k, unsigned n)
    {
        need.insert({k, n});
        rtN = std::max(rtN, n);
    }

    void mulCore(const std::string &dst, unsigned n, const Value *X, const Value *Y)
    {
        copyTo("RTA", n, X);
        copyTo("RTB", n, Y);
        E("lcall " + helperName('m', n));
        needHelper('m', n);
        copyLabel(dst, "RTP", n);
    }

    void mulHelper(unsigned n)
    {
        std::string lp = nl(), sk = nl();
        zero("RTP", n);
        E("mov r7,#" + std::to_string(8 * n));
        L(lp);
        E("mov a,RTB");
        E("jnb acc.0," + sk);
        addLabel("RTP", "RTA", n);
        L(sk);
        shl1("RTA", n);
        shr1("RTB", n, false);
        loopBack(lp);
        E("ret");
    }

    // Unsigned restoring division of q (in place -> quotient) by dv; r = remainder.
    void udivCore(const std::string &q, const std::string &r, const std::string &dv,
                  unsigned n)
    {
        std::string t = "RTT", lp = nl(), doit = nl(), skip = nl();
        zero(r, n);
        E("mov r7,#" + std::to_string(8 * n));
        L(lp);
        shl1(q, n);
        for (unsigned k = 0; k < n; k++) { // carry from q's top bit enters r
            E("mov a," + at(r, k));
            E("rlc a");
            E("mov " + at(r, k) + ",a");
        }
        E("clr a");
        E("rlc a");
        E("mov r6,a"); // bit shifted out of r
        E("clr c");
        for (unsigned k = 0; k < n; k++) {
            E("mov a," + at(r, k));
            E("subb a," + at(dv, k));
            E("mov " + at(t, k) + ",a");
        }
        E("jnc " + doit);
        E("mov a,r6");
        E("jz " + skip);
        L(doit);
        copyLabel(r, t, n, false); // inside the r7 loop
        E("orl " + q + ",#0x01");
        L(skip);
        loopBack(lp);
    }

    void divRem(const Instruction &I)
    {
        unsigned n = slotSize[&I];
        unsigned op = I.getOpcode();
        bool sgn = op == Instruction::SDiv || op == Instruction::SRem;
        bool rem = op == Instruction::URem || op == Instruction::SRem;
        std::string q = "RTA", r = "RTP", dv = "RTB";
        copyTo(q, n, I.getOperand(0));
        copyTo(dv, n, I.getOperand(1));
        if (sgn) {
            for (auto [l, reg] : {std::pair<std::string, const char *>{q, "r4"}, {dv, "r5"}}) {
                std::string s = nl();
                E("mov a," + at(l, n - 1));
                E("rlc a");
                E("clr a");
                E("rlc a");
                E(std::string("mov ") + reg + ",a");
                E("jz " + s);
                negate(l, n);
                L(s);
            }
        }
        E("lcall " + helperName('d', n));
        needHelper('d', n);
        if (sgn) {
            std::string s = nl();
            if (rem) {
                E("mov a,r4");
            } else {
                E("mov a,r4");
                E("xrl a,r5");
            }
            E("jz " + s);
            negate(rem ? r : q, n);
            L(s);
        }
        copyLabel(slot.at(&I), rem ? r : q, n);
    }

    // Byte loop over len bytes: memcpy (src != nullptr) or memset (val).
    void memLoop(const Value *Dst, const Value *Src, const Value *Val, const Value *Len)
    {
        std::string lp = nl(), done = nl();
        E("mov r4," + B(Dst, 0));
        E("mov r5," + B(Dst, 1));
        if (Src) {
            E("mov r2," + B(Src, 0));
            E("mov r3," + B(Src, 1));
        } else {
            E("mov r2," + B(Val, 0));
        }
        E("mov r6," + B(Len, 0));
        E("mov r7," + B(Len, 1));
        int sp = Src ? space(Src) : 0;
        if (sp == 2) { // source space known only at run time: pick one of two loops
            std::string c = nl(), e = nl();
            branchIfCode("r3", c);
            memLoopBody(lp, done, true, false);
            L(c);
            memLoopBody(nl(), done, true, true);
            L(done);
            return;
        }
        memLoopBody(lp, done, Src != nullptr, sp == 1);
        L(done);
    }

    void memLoopBody(const std::string &lp, const std::string &done, bool copy, bool codeSrc)
    {
        const bool Src = copy;
        L(lp);
        E("mov a,r6");
        E("orl a,r7");
        E("jnz " + lp + "_go");
        E("ljmp " + done);
        L(lp + "_go");
        if (Src) {
            E("mov dpl,r2");
            E("mov dph,r3");
            if (codeSrc) {
                E("clr a");
                E("movc a,@a+dptr");
            } else {
                E("movx a,@dptr");
            }
            E("inc dptr");
            E("mov r2,dpl");
            E("mov r3,dph");
        } else {
            E("mov a,r2");
        }
        E("mov dpl,r4");
        E("mov dph,r5");
        E("movx @dptr,a");
        E("inc dptr");
        E("mov r4,dpl");
        E("mov r5,dph");
        E("clr c");
        E("mov a,r6");
        E("subb a,#0x01");
        E("mov r6,a");
        E("mov a,r7");
        E("subb a,#0x00");
        E("mov r7,a");
        E("ljmp " + lp);
    }

    // Phi copies for the edge From -> To, into the phi temporaries.
    void edge(const BasicBlock *From, const BasicBlock *To)
    {
        for (const PHINode &PN : To->phis())
            copyTo(phiTmp.at(&PN), slotSize[&PN], PN.getIncomingValueForBlock(From));
    }

    void jumpEdge(const BasicBlock *From, const BasicBlock *To)
    {
        edge(From, To);
        E("ljmp " + blab.at(To));
    }

    // Inline asm in 8051 syntax. Operands: "r" -> DATA address of byte 0 (write
    // ($N+1) for the next byte), "i"/"n" -> #constant. "$$" is a literal '$'.
    void emitInlineAsm(const CallInst &CI)
    {
        auto *IA = cast<InlineAsm>(CI.getCalledOperand());
        std::vector<std::string> ops;
        std::string outSlot;
        unsigned argNo = 0;
        for (const InlineAsm::ConstraintInfo &C : IA->ParseConstraints()) {
            if (C.Type == InlineAsm::isClobber)
                continue;
            std::string code = C.Codes.empty() ? "" : C.Codes[0];
            if (C.Type == InlineAsm::isOutput) {
                if (!outSlot.empty() || C.isIndirect)
                    die("inline asm: only one direct output is supported", &CI);
                if (code != "r")
                    die("inline asm output constraint " + code, &CI);
                outSlot = newSlot(slotSize[&CI]);
                ops.push_back(outSlot);
                continue;
            }
            if (C.isIndirect)
                die("inline asm: memory operands are not supported", &CI);
            const Value *A = CI.getArgOperand(argNo++);
            if (code == "i" || code == "n") {
                auto *K = dyn_cast<ConstantInt>(A);
                if (!K)
                    die("inline asm: \"i\" operand is not a constant", &CI);
                ops.push_back("#" + std::to_string(K->getSExtValue()));
            } else if (code == "r" || code == "g") {
                ops.push_back(addrOf(A, sz(A->getType())));
            } else {
                die("inline asm constraint " + code, &CI);
            }
        }
        std::string t = IA->getAsmString().str(), out;
        for (size_t i = 0; i < t.size(); i++) {
            if (t[i] != '$') {
                out += t[i];
                continue;
            }
            if (i + 1 < t.size() && t[i + 1] == '$') {
                out += '$';
                i++;
                continue;
            }
            size_t j = i + 1;
            bool brace = j < t.size() && t[j] == '{';
            if (brace)
                j++;
            size_t st = j;
            while (j < t.size() && isdigit((unsigned char)t[j]))
                j++;
            if (st == j)
                die("inline asm: bad operand reference", &CI);
            unsigned n = std::stoul(t.substr(st, j - st));
            if (n >= ops.size())
                die("inline asm: operand number out of range", &CI);
            out += ops[n];
            if (brace && j < t.size() && t[j] == '}')
                j++;
            i = j - 1;
        }
        size_t p = 0;
        while (p <= out.size()) {
            size_t e = out.find('\n', p);
            std::string line = out.substr(p, e == std::string::npos ? std::string::npos : e - p);
            while (!line.empty() && (line[0] == ' ' || line[0] == '\t'))
                line.erase(0, 1);
            if (!line.empty())
                E(line);
            if (e == std::string::npos)
                break;
            p = e + 1;
        }
        if (!outSlot.empty())
            copyLabel(slot.at(&CI), outSlot, slotSize[&CI]);
    }

    void emitCall(const CallInst &CI)
    {
        const Function *F = CI.getCalledFunction();
        if (CI.isInlineAsm()) {
            emitInlineAsm(CI);
            return;
        }
        if (F && F->isDeclaration() && F->getName() == "__t51irq_off") {
            E("mov a,ie"); // returns the old IE (EA in bit 7)
            E("clr ea");
            putA(slot.at(&CI), 0);
            return;
        }
        if (F && F->isDeclaration() && F->getName() == "__t51irq_restore") {
            byte0ToA(CI.getArgOperand(0));
            E("rlc a");
            E("mov ea,c");
            return;
        }
        const Function *Caller = CI.getFunction();
        bool rec = intraSCC(Caller, &CI);
        // Possibly-recursive call: stage args, save our frame, call, keep the
        // result in scratch while the frame is restored.
        std::vector<std::string> tmp;
        auto stageArgs = [&]() {
            for (unsigned i = 0; i < CI.arg_size(); i++) {
                unsigned n = sz(CI.getArgOperand(i)->getType());
                tmp.push_back(newSlot(n));
                copyTo(tmp.back(), n, CI.getArgOperand(i));
            }
            pushFrame(Caller);
        };
        auto finish = [&](const std::string &retLab) {
            if (!rec) {
                if (!CI.getType()->isVoidTy())
                    copyLabel(slot.at(&CI), retLab, slotSize[&CI]);
                return;
            }
            std::string r;
            if (!CI.getType()->isVoidTy()) {
                r = newSlot(slotSize[&CI]);
                copyLabel(r, retLab, slotSize[&CI]);
            }
            popFrame(Caller);
            if (!r.empty())
                copyLabel(slot.at(&CI), r, slotSize[&CI]);
        };
        if (!F) { // indirect: args/ret through the shared IND area, target in DPTR
            if (rec) {
                std::string fp = newSlot(2);
                copyTo(fp, 2, CI.getCalledOperand());
                stageArgs();
                unsigned off = 0;
                for (unsigned i = 0; i < CI.arg_size(); i++) {
                    unsigned n = sz(CI.getArgOperand(i)->getType());
                    copyLabel("IND+" + std::to_string(off), tmp[i], n);
                    off += n;
                }
                E("mov dpl," + fp);
                E("mov dph,(" + fp + "+1)");
            } else {
                unsigned off = 0;
                for (unsigned i = 0; i < CI.arg_size(); i++) {
                    unsigned n = sz(CI.getArgOperand(i)->getType());
                    copyTo("IND+" + std::to_string(off), n, CI.getArgOperand(i));
                    off += n;
                }
                loadDptr(CI.getCalledOperand());
            }
            E("lcall __t51_icall");
            needIcall = true;
            finish("INDR");
            return;
        }
        if (F->isIntrinsic()) {
            switch (F->getIntrinsicID()) {
            case Intrinsic::assume:
            case Intrinsic::lifetime_start:
            case Intrinsic::lifetime_end:
            case Intrinsic::dbg_value:
            case Intrinsic::dbg_declare:
                return;
            case Intrinsic::fshl:
            case Intrinsic::fshr: {
                auto *C = dyn_cast<ConstantInt>(CI.getArgOperand(2));
                if (!C)
                    die("non-constant funnel shift", &CI);
                unsigned n = sz(CI.getType()), W = 8 * n;
                unsigned c = C->getZExtValue() % W;
                bool left = F->getIntrinsicID() == Intrinsic::fshl;
                const Value *Hi = CI.getArgOperand(0), *Lo = CI.getArgOperand(1);
                if (c == 0) {
                    copyTo(slot.at(&CI), n, left ? Hi : Lo);
                    return;
                }
                unsigned lsh = left ? c : W - c;
                std::string t1 = newSlot(n), t2 = newSlot(n);
                shift(t1, n, Hi, lsh, Instruction::Shl);
                shift(t2, n, Lo, W - lsh, Instruction::LShr);
                for (unsigned k = 0; k < n; k++) {
                    E("mov a," + at(t1, k));
                    E("orl a," + at(t2, k));
                    E("mov " + D(&CI, k) + ",a");
                }
                return;
            }
            case Intrinsic::memcpy:
            case Intrinsic::memmove: // forward copy; overlapping memmove unsupported
                memLoop(CI.getArgOperand(0), CI.getArgOperand(1), nullptr,
                        CI.getArgOperand(2));
                return;
            case Intrinsic::memset:
                memLoop(CI.getArgOperand(0), nullptr, CI.getArgOperand(1),
                        CI.getArgOperand(2));
                return;
            case Intrinsic::smin:
            case Intrinsic::smax:
            case Intrinsic::umin:
            case Intrinsic::umax: {
                static const std::map<Intrinsic::ID, CmpInst::Predicate> P = {
                    {Intrinsic::smin, CmpInst::ICMP_SLT},
                    {Intrinsic::smax, CmpInst::ICMP_SGT},
                    {Intrinsic::umin, CmpInst::ICMP_ULT},
                    {Intrinsic::umax, CmpInst::ICMP_UGT}};
                const Value *X = CI.getArgOperand(0), *Y = CI.getArgOperand(1);
                std::string t = nl(), e = nl();
                cmpToCarry(P.at(F->getIntrinsicID()), X, Y);
                E("jc " + t);
                copyTo(slot.at(&CI), slotSize[&CI], Y);
                E("ljmp " + e);
                L(t);
                copyTo(slot.at(&CI), slotSize[&CI], X);
                L(e);
                return;
            }
            case Intrinsic::stacksave:
                E("mov " + D(&CI, 0) + ",SSP");
                E("mov " + D(&CI, 1) + ",(SSP+1)");
                return;
            case Intrinsic::stackrestore:
                E("mov SSP," + B(CI.getArgOperand(0), 0));
                E("mov (SSP+1)," + B(CI.getArgOperand(0), 1));
                return;
            case Intrinsic::trap:
            case Intrinsic::debugtrap:
            case Intrinsic::ubsantrap:
                E("sjmp .");
                return;
            case Intrinsic::ctpop: {
                // count set bits byte by byte; result fits one byte
                unsigned n = sz(CI.getArgOperand(0)->getType());
                std::string cnt = newSlot(1);
                E("mov " + cnt + ",#0x00");
                for (unsigned k = 0; k < n; k++) {
                    std::string lp = nl();
                    E("mov a," + B(CI.getArgOperand(0), k));
                    E("mov r7,#8");
                    L(lp);
                    E("rrc a");
                    E("xch a," + cnt);
                    E("addc a,#0x00");
                    E("xch a," + cnt);
                    E("djnz r7," + lp);
                }
                zero(slot.at(&CI), slotSize[&CI]);
                E("mov " + D(&CI, 0) + "," + cnt);
                return;
            }
            case Intrinsic::ctlz:
            case Intrinsic::cttz: {
                // scan bits from the top (ctlz) or bottom (cttz); 8n when zero
                bool lz = F->getIntrinsicID() == Intrinsic::ctlz;
                unsigned n = sz(CI.getArgOperand(0)->getType());
                std::string t = newSlot(n), cnt = newSlot(1), lp = nl(), done = nl(), go = nl();
                copyTo(t, n, CI.getArgOperand(0));
                E("mov " + cnt + ",#0x00");
                E("mov r7,#" + std::to_string(8 * n));
                L(lp);
                if (lz)
                    shl1(t, n); // top bit -> C
                else
                    shr1(t, n, false); // bottom bit -> C
                E("jnc " + go);
                E("ljmp " + done);
                L(go);
                E("inc " + cnt);
                loopBack(lp);
                L(done);
                zero(slot.at(&CI), slotSize[&CI]);
                E("mov " + D(&CI, 0) + "," + cnt);
                return;
            }
            case Intrinsic::uadd_sat:
            case Intrinsic::usub_sat: {
                unsigned n = slotSize[&CI];
                bool add = F->getIntrinsicID() == Intrinsic::uadd_sat;
                std::string ok = nl();
                if (!add)
                    E("clr c");
                for (unsigned k = 0; k < n; k++) {
                    E("mov a," + B(CI.getArgOperand(0), k));
                    E(std::string(add ? (k ? "addc" : "add") : "subb") + " a," +
                      B(CI.getArgOperand(1), k));
                    E("mov " + D(&CI, k) + ",a");
                }
                E("jnc " + ok);
                for (unsigned k = 0; k < n; k++)
                    E("mov " + D(&CI, k) + (add ? ",#0xFF" : ",#0x00"));
                L(ok);
                return;
            }
            case Intrinsic::sadd_sat:
            case Intrinsic::ssub_sat: {
                // r = a op b; overflow iff OV after the top byte
                unsigned n = slotSize[&CI];
                bool add = F->getIntrinsicID() == Intrinsic::sadd_sat;
                std::string ok = nl(), neg = nl(), end = nl();
                if (!add)
                    E("clr c");
                for (unsigned k = 0; k < n; k++) {
                    E("mov a," + B(CI.getArgOperand(0), k));
                    E(std::string(add ? (k ? "addc" : "add") : "subb") + " a," +
                      B(CI.getArgOperand(1), k));
                    E("mov " + D(&CI, k) + ",a");
                }
                E("jnb ov," + ok);
                E("mov a," + B(CI.getArgOperand(0), n - 1)); // saturate toward a's sign
                E("jb acc.7," + neg);
                for (unsigned k = 0; k < n; k++)
                    E("mov " + D(&CI, k) + (k == n - 1 ? ",#0x7F" : ",#0xFF"));
                E("sjmp " + end);
                L(neg);
                for (unsigned k = 0; k < n; k++)
                    E("mov " + D(&CI, k) + (k == n - 1 ? ",#0x80" : ",#0x00"));
                L(end);
                L(ok);
                return;
            }
            case Intrinsic::bswap: {
                unsigned n = slotSize[&CI];
                for (unsigned k = 0; k < n; k++)
                    E("mov " + D(&CI, k) + "," + B(CI.getArgOperand(0), n - 1 - k));
                return;
            }
            case Intrinsic::bitreverse:
                if (!CI.getType()->isIntegerTy(1))
                    die("bitreverse wider than i1", &CI);
                copyTo(slot.at(&CI), 1, CI.getArgOperand(0));
                return;
            case Intrinsic::abs: {
                unsigned n = slotSize[&CI];
                std::string s = nl();
                copyTo(slot.at(&CI), n, CI.getArgOperand(0));
                E("mov a," + D(&CI, n - 1));
                E("jnb acc.7," + s);
                negate(slot.at(&CI), n);
                L(s);
                return;
            }
            default:
                die("unsupported intrinsic", &CI);
            }
        }
        if (F->isDeclaration() && F->getName().starts_with("__t51sdcc_")) {
            // SDCC __reentrant ABI: arg1 in DPL/DPH/B/A, arg2 pushed byte 0 first,
            // result in DPL/DPH/B/A; the caller pops arg2.
            std::vector<std::string> a;
            for (unsigned i = 0; i < CI.arg_size(); i++) {
                a.push_back(newSlot(4));
                copyTo(a.back(), 4, CI.getArgOperand(i));
            }
            if (a.size() > 1)
                for (unsigned k = 0; k < 4; k++) {
                    E("mov a," + at(a[1], k));
                    E("push acc");
                }
            E("mov dpl," + a[0]);
            E("mov dph,(" + a[0] + "+1)");
            E("mov b,(" + a[0] + "+2)");
            E("mov a,(" + a[0] + "+3)");
            E("lcall ___" + F->getName().substr(10).str());
            if (a.size() > 1) {
                E("mov r7,a");
                E("mov a,sp");
                E("add a,#0xFC");
                E("mov sp,a");
                E("mov a,r7");
            }
            if (!CI.getType()->isVoidTy()) {
                std::string r = newSlot(4);
                E("mov " + r + ",dpl");
                E("mov (" + r + "+1),dph");
                E("mov (" + r + "+2),b");
                E("mov (" + r + "+3),a");
                copyLabel(slot.at(&CI), r, slotSize[&CI]);
            }
            return;
        }
        if (F->isDeclaration())
            die("call to external function", &CI);
        if (rec) {
            stageArgs();
            for (unsigned i = 0; i < CI.arg_size(); i++)
                copyLabel(slot.at(F->getArg(i)), tmp[i], slotSize[F->getArg(i)]);
        } else {
            for (unsigned i = 0; i < CI.arg_size(); i++) {
                const Argument *A = F->getArg(i);
                copyTo(slot.at(A), slotSize[A], CI.getArgOperand(i));
            }
        }
        E("lcall " + fname.at(F));
        finish(CI.getType()->isVoidTy() ? "" : fret.at(F));
    }

    void emitGEP(const GetElementPtrInst &G)
    {
        std::string d = slot.at(&G);
        copyTo(d, 2, G.getPointerOperand());
        int64_t off = 0;
        for (auto GTI = gep_type_begin(G); GTI != gep_type_end(G); ++GTI) {
            const Value *Idx = GTI.getOperand();
            if (StructType *ST = GTI.getStructTypeOrNull()) {
                unsigned f = cast<ConstantInt>(Idx)->getZExtValue();
                off += DL.getStructLayout(ST)->getElementOffset(f);
                continue;
            }
            uint64_t es = GTI.getSequentialElementStride(DL);
            if (auto *C = dyn_cast<ConstantInt>(Idx)) {
                off += C->getSExtValue() * (int64_t)es;
                continue;
            }
            if (sz(Idx->getType()) != 2)
                die("GEP index not 16-bit", &G);
            // d += Idx * es, as a sum of shifted copies of Idx.
            for (unsigned bit = 0; bit < 16; bit++) {
                if (!((es >> bit) & 1))
                    continue;
                std::string t = newSlot(2);
                shift(t, 2, Idx, bit, Instruction::Shl);
                addLabel(d, t, 2);
            }
        }
        if (off) {
            E("mov a," + at(d, 0));
            E("add a," + imm((unsigned)off));
            E("mov " + at(d, 0) + ",a");
            E("mov a," + at(d, 1));
            E("addc a," + imm((unsigned)(off >> 8)));
            E("mov " + at(d, 1) + ",a");
        }
    }

    void emitInst(const Instruction &I)
    {
        scrOff = 0;
        unsigned op = I.getOpcode();
        bool exempt = op == Instruction::Mul || op == Instruction::UDiv ||
                      op == Instruction::SDiv || op == Instruction::URem ||
                      op == Instruction::SRem || op == Instruction::PHI ||
                      op == Instruction::ZExt || op == Instruction::BitCast ||
                      op == Instruction::Freeze || op == Instruction::Select ||
                      (op == Instruction::Trunc && !I.getType()->isIntegerTy(1));
        if (auto *CI = dyn_cast<CallInst>(&I))
            if (!CI->getCalledFunction() || !CI->getCalledFunction()->isIntrinsic())
                exempt = true;
        std::vector<std::pair<const Value *, std::string>> saved;
        std::string resX;
        if (!exempt) {
            for (const Value *Op : I.operands())
                if (slotted(Op) && isX(Op)) {
                    std::string s = newSlot(slotSize[Op]);
                    copyLabel(s, slot[Op], slotSize[Op]);
                    saved.push_back({Op, slot[Op]});
                    slot[Op] = s;
                }
            if (slotted(&I) && isX(&I)) {
                resX = slot[&I];
                saved.push_back({&I, resX});
                slot[&I] = newSlot(slotSize[&I]);
            }
        }
        std::string resD = resX.empty() ? "" : slot[&I];
        emitInstBody(I);
        if (!resX.empty())
            copyLabel(resX, resD, slotSize[&I]);
        for (auto &[V, l] : saved)
            slot[V] = l;
    }

    void emitInstBody(const Instruction &I)
    {
        const BasicBlock *BB = I.getParent();
        switch (I.getOpcode()) {
        case Instruction::PHI:
            return; // handled at block entry
        case Instruction::Add:
        case Instruction::Sub: {
            unsigned n = slotSize[&I];
            if (n > SMALL) {
                copyTo(slot.at(&I), n, I.getOperand(0));
                std::string b = addrOf(I.getOperand(1), n);
                wideOp(I.getOpcode() == Instruction::Add ? "addn" : "subn", slot.at(&I), b, n);
                return;
            }
            bool add = I.getOpcode() == Instruction::Add;
            if (!add)
                E("clr c");
            for (unsigned k = 0; k < n; k++) {
                E("mov a," + B(I.getOperand(0), k));
                E(std::string(add ? (k ? "addc" : "add") : "subb") + " a," +
                  B(I.getOperand(1), k));
                E("mov " + D(&I, k) + ",a");
            }
            return;
        }
        case Instruction::And:
        case Instruction::Or:
        case Instruction::Xor: {
            const char *op = I.getOpcode() == Instruction::And  ? "anl"
                             : I.getOpcode() == Instruction::Or ? "orl"
                                                                : "xrl";
            if (slotSize[&I] > SMALL) {
                unsigned n = slotSize[&I];
                copyTo(slot.at(&I), n, I.getOperand(0));
                std::string b = addrOf(I.getOperand(1), n);
                wideOp(I.getOpcode() == Instruction::And  ? "andn"
                       : I.getOpcode() == Instruction::Or ? "orn"
                                                          : "xorn",
                       slot.at(&I), b, n);
                return;
            }
            for (unsigned k = 0; k < slotSize[&I]; k++) {
                E("mov a," + B(I.getOperand(0), k));
                E(std::string(op) + " a," + B(I.getOperand(1), k));
                E("mov " + D(&I, k) + ",a");
            }
            return;
        }
        case Instruction::Shl:
        case Instruction::LShr:
        case Instruction::AShr: {
            unsigned n = slotSize[&I];
            if (auto *C = dyn_cast<ConstantInt>(I.getOperand(1))) {
                shift(slot.at(&I), n, I.getOperand(0), C->getZExtValue(), I.getOpcode());
                return;
            }
            char k = I.getOpcode() == Instruction::Shl    ? 'l'
                     : I.getOpcode() == Instruction::LShr ? 'r'
                                                          : 'a';
            if (n > SMALL) {
                std::string d = slot.at(&I);
                copyTo(d, n, I.getOperand(0));
                E("mov a," + B(I.getOperand(1), 0));
                E("mov r6,a");
                E("mov r0,#" + d);
                E("mov r7,#" + std::to_string(n));
                callW(k == 'l' ? "shln" : k == 'r' ? "lshrn" : "ashrn");
                return;
            }
            if (varShiftUses[{k, n}] < 2) { // inline loop: cheaper for a single use
                std::string d = slot.at(&I), lp = nl(), go = nl(), done = nl();
                copyTo(d, n, I.getOperand(0));
                E("mov a," + B(I.getOperand(1), 0));
                E("jnz " + go);
                E("ljmp " + done);
                L(go);
                E("mov r7,a");
                L(lp);
                if (k == 'l')
                    shl1(d, n);
                else
                    shr1(d, n, k == 'a');
                loopBack(lp);
                L(done);
                return;
            }
            // amount first: a staged operand may sit where RTA overlays scratch
            E("mov a," + B(I.getOperand(1), 0));
            E("mov r7,a");
            copyTo("RTA", n, I.getOperand(0));
            E("lcall " + helperName(k, n));
            needHelper(k, n);
            copyLabel(slot.at(&I), "RTA", n);
            return;
        }
        case Instruction::Mul:
            mulCore(slot.at(&I), slotSize[&I], I.getOperand(0), I.getOperand(1));
            return;
        case Instruction::UDiv:
        case Instruction::URem:
        case Instruction::SDiv:
        case Instruction::SRem:
            divRem(I);
            return;
        case Instruction::Alloca: {
            auto *A = cast<AllocaInst>(&I);
            if (!dynAlloca.count(A))
                return; // static XDATA area, address is a link-time constant
            E("mov " + D(&I, 0) + ",SSP");
            E("mov " + D(&I, 1) + ",(SSP+1)");
            auto *Sz = dyn_cast<ConstantInt>(A->getArraySize());
            bumpSSP(Sz && Sz->getZExtValue() == 1 ? nullptr : A->getArraySize(),
                    DL.getTypeAllocSize(A->getAllocatedType()));
            return;
        }
        case Instruction::Trunc:
            if (I.getType()->isIntegerTy(1)) {
                E("mov a," + B(I.getOperand(0), 0));
                E("anl a,#0x01");
                E("mov " + D(&I, 0) + ",a");
                return;
            }
            copyTo(slot.at(&I), slotSize[&I], I.getOperand(0));
            return;
        case Instruction::ZExt:
        case Instruction::Freeze:
        case Instruction::PtrToInt:
        case Instruction::IntToPtr:
        case Instruction::BitCast:
            copyTo(slot.at(&I), slotSize[&I], I.getOperand(0));
            return;
        case Instruction::SExt: {
            const Value *S = I.getOperand(0);
            unsigned sn = sz(S->getType()), n = slotSize[&I];
            bool fromI1 = S->getType()->isIntegerTy(1);
            if (!fromI1)
                copyTo(slot.at(&I), sn, S);
            else
                sn = 0;
            E("mov a," + B(S, fromI1 ? 0 : sn - 1));
            E(fromI1 ? "rrc a" : "rlc a");
            E("clr a");
            E("subb a,#0x00");
            for (unsigned k = sn; k < n; k++)
                E("mov " + D(&I, k) + ",a");
            return;
        }
        case Instruction::ICmp: {
            auto &C = cast<ICmpInst>(I);
            cmpToCarry(C.getPredicate(), C.getOperand(0), C.getOperand(1));
            E("clr a");
            E("rlc a");
            E("mov " + D(&I, 0) + ",a");
            return;
        }
        case Instruction::Select: {
            auto &S = cast<SelectInst>(I);
            std::string t = nl(), e = nl();
            byte0ToA(S.getCondition());
            E("jnz " + t);
            copyTo(slot.at(&I), slotSize[&I], S.getFalseValue());
            E("ljmp " + e);
            L(t);
            copyTo(slot.at(&I), slotSize[&I], S.getTrueValue());
            L(e);
            return;
        }
        case Instruction::Load: {
            const Value *P = cast<LoadInst>(I).getPointerOperand();
            int sp = space(P);
            loadDptr(P);
            auto body = [&](bool code) {
                for (unsigned k = 0; k < slotSize[&I]; k++) {
                    if (k)
                        E("inc dptr");
                    if (code) {
                        E("clr a");
                        E("movc a,@a+dptr");
                    } else {
                        E("movx a,@dptr");
                    }
                    E("mov " + D(&I, k) + ",a");
                }
            };
            if (sp == 2) {
                std::string c = nl(), e = nl();
                branchIfCode("dph", c);
                body(false);
                E("ljmp " + e);
                L(c);
                body(true);
                L(e);
            } else {
                body(sp == 1);
            }
            return;
        }
        case Instruction::Store: {
            auto &S = cast<StoreInst>(I);
            const Value *V = S.getValueOperand();
            if (space(S.getPointerOperand()) == 1)
                return; // store into CODE: undefined behaviour, nothing to write
            loadDptr(S.getPointerOperand());
            for (unsigned k = 0; k < sz(V->getType()); k++) {
                if (k)
                    E("inc dptr");
                E("mov a," + B(V, k));
                E("movx @dptr,a");
            }
            return;
        }
        case Instruction::GetElementPtr:
            emitGEP(cast<GetElementPtrInst>(I));
            return;
        case Instruction::Call:
            emitCall(cast<CallInst>(I));
            return;
        case Instruction::Ret: {
            auto &R = cast<ReturnInst>(I);
            if (const Value *V = R.getReturnValue())
                copyTo(fret.at(BB->getParent()), sz(V->getType()), V);
            if (hasDyn.count(BB->getParent())) { // release this activation's allocas
                E("mov SSP," + spsave.at(BB->getParent()));
                E("mov (SSP+1),(" + spsave.at(BB->getParent()) + "+1)");
            }
            E("ret");
            return;
        }
#if LLVM_VERSION_MAJOR >= 23
        case Instruction::UncondBr:
            jumpEdge(BB, cast<UncondBrInst>(I).getSuccessor());
            return;
        case Instruction::CondBr: {
            auto &Br = cast<CondBrInst>(I);
#else
        case Instruction::Br: {
            auto &Br = cast<BranchInst>(I);
            if (Br.isUnconditional()) {
                jumpEdge(BB, Br.getSuccessor(0));
                return;
            }
#endif
            std::string t = nl(), f = nl();
            E("mov a," + B(Br.getCondition(), 0));
            E("jnz " + t);
            E("ljmp " + f);
            L(t);
            jumpEdge(BB, Br.getSuccessor(0));
            L(f);
            jumpEdge(BB, Br.getSuccessor(1));
            return;
        }
        case Instruction::Switch: {
            auto &SW = cast<SwitchInst>(I);
            for (auto &Case : SW.cases()) {
                std::string m = nl(), nx = nl();
                neToCarry(SW.getCondition(), Case.getCaseValue(),
                          sz(SW.getCondition()->getType()));
                E("jnc " + m);
                E("ljmp " + nx);
                L(m);
                jumpEdge(BB, Case.getCaseSuccessor());
                L(nx);
            }
            jumpEdge(BB, SW.getDefaultDest());
            return;
        }
        case Instruction::ExtractElement: {
            auto *C = dyn_cast<ConstantInt>(I.getOperand(1));
            if (!C)
                die("extractelement with variable index", &I);
            unsigned es = sz(I.getType()), base = (unsigned)C->getZExtValue() * es;
            for (unsigned k = 0; k < es; k++)
                E("mov " + D(&I, k) + "," + B(I.getOperand(0), base + k));
            return;
        }
        case Instruction::InsertElement: {
            auto *C = dyn_cast<ConstantInt>(I.getOperand(2));
            if (!C)
                die("insertelement with variable index", &I);
            unsigned n = slotSize[&I], es = sz(I.getOperand(1)->getType());
            unsigned base = (unsigned)C->getZExtValue() * es;
            for (unsigned k = 0; k < n; k++)
                E("mov " + D(&I, k) + "," +
                  (k >= base && k < base + es ? B(I.getOperand(1), k - base)
                                              : B(I.getOperand(0), k)));
            return;
        }
        case Instruction::ShuffleVector: {
            auto &SV = cast<ShuffleVectorInst>(I);
            auto *VT = cast<FixedVectorType>(SV.getOperand(0)->getType());
            unsigned es = (unsigned)DL.getTypeAllocSize(VT->getElementType());
            unsigned nin = VT->getNumElements();
            for (unsigned i = 0; i < SV.getShuffleMask().size(); i++) {
                int m = SV.getMaskValue(i);
                for (unsigned k = 0; k < es; k++)
                    E("mov " + D(&I, i * es + k) + "," +
                      (m < 0 ? std::string("#0x00")
                             : B(SV.getOperand(m < (int)nin ? 0 : 1), (m % nin) * es + k)));
            }
            return;
        }
        case Instruction::Unreachable:
            E("sjmp .");
            return;
        default:
            die("unsupported instruction", &I);
        }
    }

    // Initializer bytes as operand texts (constants or symbol relocations).
    void serialize(const Constant *C, std::vector<std::string> &out, uint64_t off)
    {
        if (isa<ConstantAggregateZero>(C) || isa<ConstantPointerNull>(C) ||
            isa<UndefValue>(C))
            return;
        if (auto *CDS = dyn_cast<ConstantDataSequential>(C)) {
            for (unsigned i = 0; i < CDS->getNumElements(); i++)
                serialize(CDS->getElementAsConstant(i), out,
                          off + i * DL.getTypeAllocSize(CDS->getElementType()));
            return;
        }
        if (auto *CV = dyn_cast<ConstantVector>(C)) {
            uint64_t es = DL.getTypeAllocSize(CV->getType()->getElementType());
            for (unsigned i = 0; i < CV->getNumOperands(); i++)
                serialize(CV->getOperand(i), out, off + i * es);
            return;
        }
        if (auto *CA = dyn_cast<ConstantArray>(C)) {
            uint64_t es = DL.getTypeAllocSize(CA->getType()->getElementType());
            for (unsigned i = 0; i < CA->getNumOperands(); i++)
                serialize(CA->getOperand(i), out, off + i * es);
            return;
        }
        if (auto *CS = dyn_cast<ConstantStruct>(C)) {
            const StructLayout *SL = DL.getStructLayout(CS->getType());
            for (unsigned i = 0; i < CS->getNumOperands(); i++)
                serialize(CS->getOperand(i), out, off + SL->getElementOffset(i));
            return;
        }
        unsigned n = DL.getTypeStoreSize(C->getType());
        for (unsigned k = 0; k < n; k++)
            out.at(off + k) = B(C, k);
    }

    // Static frames require an acyclic call graph.
    void checkNoRecursion()
    {
        std::map<const Function *, int> state; // 1 = on stack, 2 = done
        std::function<void(const Function *)> dfs = [&](const Function *F) {
            state[F] = 1;
            for (const BasicBlock &BB : *F)
                for (const Instruction &I : BB)
                    if (auto *CB = dyn_cast<CallBase>(&I))
                        for (const Function *G : targets(CB)) {
                            if (state[G] == 1)
                                die("recursion (" + G->getName().str() +
                                    ") unsupported with static frames");
                            if (!state[G])
                                dfs(G);
                        }
            state[F] = 2;
        };
        for (const Function &F : M)
            if (!F.isDeclaration() && !state[&F])
                dfs(&F);
    }

    bool slotted(const Value *V) const
    {
        if (isa<Argument>(V))
            return true;
        auto *I = dyn_cast<Instruction>(V);
        if (!I || I->getType()->isVoidTy())
            return false;
        if (auto *A = dyn_cast<AllocaInst>(I))
            return dynAlloca.count(A) != 0;
        return true;
    }

    // --- recursion support ---
    std::map<const Function *, unsigned> sccId;
    std::set<const Function *> recursive;
    std::set<const AllocaInst *> dynAlloca;   // allocated on the soft stack
    std::set<const Function *> hasDyn;        // functions with dynamic allocas
    std::map<const Function *, std::string> spsave; // SSP at entry
    std::set<std::string> needSS;             // soft-stack helpers used
    unsigned sstackSize = 1024;

    void computeSCC()
    {
        std::map<const Function *, unsigned> idx, low;
        std::set<const Function *> on;
        std::vector<const Function *> st;
        unsigned counter = 0, nscc = 0;
        std::function<void(const Function *)> tarjan = [&](const Function *F) {
            idx[F] = low[F] = ++counter;
            st.push_back(F);
            on.insert(F);
            for (const BasicBlock &BB : *F)
                for (const Instruction &I : BB)
                    if (auto *CB = dyn_cast<CallBase>(&I))
                        for (const Function *G : targets(CB)) {
                            if (!idx.count(G)) {
                                tarjan(G);
                                low[F] = std::min(low[F], low[G]);
                            } else if (on.count(G)) {
                                low[F] = std::min(low[F], idx[G]);
                            }
                        }
            if (low[F] == idx[F]) {
                std::vector<const Function *> comp;
                const Function *G;
                do {
                    G = st.back();
                    st.pop_back();
                    on.erase(G);
                    sccId[G] = nscc;
                    comp.push_back(G);
                } while (G != F);
                bool rec = comp.size() > 1;
                for (const BasicBlock &BB : *F)
                    for (const Instruction &I : BB)
                        if (auto *CB = dyn_cast<CallBase>(&I))
                            for (const Function *T : targets(CB))
                                rec |= T == F;
                if (rec)
                    for (const Function *C : comp)
                        recursive.insert(C);
                nscc++;
            }
        };
        for (const Function &F : M)
            if (!F.isDeclaration() && !idx.count(&F))
                tarjan(&F);
    }

    bool intraSCC(const Function *Caller, const CallBase *CB)
    {
        if (!recursive.count(Caller))
            return false;
        for (const Function *T : targets(CB))
            if (sccId.at(T) == sccId.at(Caller))
                return true;
        return false;
    }

    unsigned hwMargin = 32; // bytes of hardware stack kept free before a recursive call
    bool needSSChk = false;
    void ssCheck()
    {
        E("lcall __t51_sschk");
        needSSChk = true;
    }

    // SSP += count * es (count: Value or null for 1)
    void bumpSSP(const Value *Count, uint64_t es)
    {
        bumpSSPRaw(Count, es);
        ssCheck();
    }
    void bumpSSPRaw(const Value *Count, uint64_t es)
    {
        if (!Count || isa<ConstantInt>(Count)) {
            uint64_t n = es * (Count ? cast<ConstantInt>(Count)->getZExtValue() : 1);
            E("mov a,SSP");
            E("add a," + imm((unsigned)n));
            E("mov SSP,a");
            E("mov a,(SSP+1)");
            E("addc a," + imm((unsigned)(n >> 8)));
            E("mov (SSP+1),a");
            return;
        }
        if (sz(Count->getType()) > 2)
            die("alloca count wider than 16 bits", Count);
        for (unsigned bit = 0; bit < 16; bit++) {
            if (!((es >> bit) & 1))
                continue;
            std::string t = newSlot(2);
            shift(t, 2, Count, bit, Instruction::Shl);
            E("mov a,SSP");
            E("add a," + t);
            E("mov SSP,a");
            E("mov a,(SSP+1)");
            E("addc a,(" + t + "+1)");
            E("mov (SSP+1),a");
        }
    }

    void pushFrame(const Function *F)
    {
        { // hardware stack: keep hwMargin bytes free for this activation
            std::string ok = nl();
            E("mov a,sp");
            E("add a," + imm(hwMargin));
            E("jnc " + ok);
            E("ljmp __t51_trap_hwstk");
            L(ok);
        }
        if (frameSize[F]) {
            E("mov r0,#FB_" + fname.at(F));
            E("mov r7,#" + std::to_string(frameSize[F]));
            E("lcall __t51_spushd");
            needSS.insert("d");
        }
        if (xframeSize[F]) {
            E("mov r2,#<XB_" + fname.at(F));
            E("mov r3,#>XB_" + fname.at(F));
            E("mov r7,#" + std::to_string(xframeSize[F]));
            E("lcall __t51_spushx");
            needSS.insert("x");
        }
    }

    void popFrame(const Function *F)
    {
        if (xframeSize[F]) {
            E("mov r2,#<XB_" + fname.at(F));
            E("mov r3,#>XB_" + fname.at(F));
            E("mov r7,#" + std::to_string(xframeSize[F]));
            E("lcall __t51_spopx");
        }
        if (frameSize[F]) {
            E("mov r0,#FB_" + fname.at(F));
            E("mov r7,#" + std::to_string(frameSize[F]));
            E("lcall __t51_spopd");
        }
    }

    void emitSoftStackHelpers()
    {
        if (!needSS.empty() || needSSChk || !recursive.empty()) {
            std::string ok = nl();
            L("__t51_sschk"); // trap when SSP passed the end of SSTK
            E("mov a,#<(SSTK+" + std::to_string(sstackSize) + ")");
            E("clr c");
            E("subb a,SSP");
            E("mov a,#>(SSTK+" + std::to_string(sstackSize) + ")");
            E("subb a,(SSP+1)");
            E("jc __t51_trap_sstk");
            E("ret");
            L("__t51_trap_sstk");
            E("sjmp .");
            L("__t51_trap_hwstk");
            E("sjmp .");
        }
        auto sub = [&]() { // SSP -= r7 ; dptr = SSP
            E("clr c");
            E("mov a,SSP");
            E("subb a,r7");
            E("mov SSP,a");
            E("mov dpl,a");
            E("mov a,(SSP+1)");
            E("subb a,#0x00");
            E("mov (SSP+1),a");
            E("mov dph,a");
        };
        if (needSS.count("d")) {
            std::string a = nl(), b = nl();
            L("__t51_spushd"); // push r7 bytes of DATA @r0
            E("mov dpl,SSP");
            E("mov dph,(SSP+1)");
            L(a);
            E("mov a,@r0");
            E("movx @dptr,a");
            E("inc dptr");
            E("inc r0");
            E("djnz r7," + a);
            E("mov SSP,dpl");
            E("mov (SSP+1),dph");
            E("ljmp __t51_sschk");
            L("__t51_spopd");
            sub();
            L(b);
            E("movx a,@dptr");
            E("mov @r0,a");
            E("inc dptr");
            E("inc r0");
            E("djnz r7," + b);
            E("ret");
        }
        if (needSS.count("x")) {
            std::string a = nl(), b = nl();
            L("__t51_spushx"); // push r7 bytes of XDATA at r3:r2
            L(a);
            E("mov dpl,r2");
            E("mov dph,r3");
            E("movx a,@dptr");
            E("inc dptr");
            E("mov r2,dpl");
            E("mov r3,dph");
            E("mov dpl,SSP");
            E("mov dph,(SSP+1)");
            E("movx @dptr,a");
            E("inc dptr");
            E("mov SSP,dpl");
            E("mov (SSP+1),dph");
            E("djnz r7," + a);
            E("ljmp __t51_sschk");
            L("__t51_spopx");
            sub();
            E("mov r4,dpl");
            E("mov r5,dph");
            L(b);
            E("mov dpl,r4");
            E("mov dph,r5");
            E("movx a,@dptr");
            E("inc dptr");
            E("mov r4,dpl");
            E("mov r5,dph");
            E("mov dpl,r2");
            E("mov dph,r3");
            E("movx @dptr,a");
            E("inc dptr");
            E("mov r2,dpl");
            E("mov r3,dph");
            E("djnz r7," + b);
            E("ret");
        }
    }

    // Frame layout with liveness-based sharing: each value gets a linear live
    // interval (over-approximated across loops) and values whose intervals do
    // not overlap share bytes. A result never shares with its own operands.
    void allocFrame(Function &F)
    {
        curF = &F;
        frameSize[&F] += 0;
        if (!F.getReturnType()->isVoidTy())
            fret[&F] = fnSlot(sz(F.getReturnType())); // fixed: read by callers
        if (hasDyn.count(&F))
        {
            // SSP save slot must be directly addressable
            std::string l = "V" + std::to_string(fslots.size());
            fslots.push_back({l, curF, frameSize[curF]});
            frameSize[curF] += 2;
            spsave[&F] = l;
        }
        unsigned base = frameSize[&F], xbase = xframeSize[&F];

        std::map<const Instruction *, unsigned> pos;
        std::map<const BasicBlock *, std::pair<unsigned, unsigned>> br;
        unsigned p = 1;
        for (BasicBlock &BB : F) {
            unsigned st = p++;
            for (Instruction &I : BB)
                pos[&I] = p++;
            br[&BB] = {st, p - 1};
        }

        // Liveness (phi operands are live-out of the incoming block).
        typedef std::set<const Value *> VS;
        std::map<const BasicBlock *, VS> use, def, in, out;
        for (BasicBlock &BB : F)
            for (Instruction &I : BB) {
                if (slotted(&I))
                    def[&BB].insert(&I);
                if (isa<PHINode>(I))
                    continue;
                for (const Value *Op : I.operands())
                    if (slotted(Op) && !def[&BB].count(Op))
                        use[&BB].insert(Op);
            }
        for (bool ch = true; ch;) {
            ch = false;
            for (BasicBlock &BB : F) {
                VS o;
                for (const BasicBlock *S : successors(&BB)) {
                    for (const Value *V : in[S])
                        if (!(isa<PHINode>(V) && cast<PHINode>(V)->getParent() == S))
                            o.insert(V);
                    for (const PHINode &PN : S->phis()) {
                        const Value *V = PN.getIncomingValueForBlock(&BB);
                        if (slotted(V))
                            o.insert(V);
                    }
                }
                VS i = use[&BB];
                for (const Value *V : o)
                    if (!def[&BB].count(V))
                        i.insert(V);
                if (o != out[&BB] || i != in[&BB]) {
                    out[&BB] = o;
                    in[&BB] = i;
                    ch = true;
                }
            }
        }

        // Intervals. Keys: values, plus phi temporaries keyed by a tag.
        struct Item { std::string *lab; unsigned n, lo, hi; };
        std::map<const void *, std::pair<unsigned, unsigned>> iv;
        auto touch = [&](const void *K, unsigned q) {
            auto it = iv.find(K);
            if (it == iv.end())
                iv[K] = {q, q};
            else {
                it->second.first = std::min(it->second.first, q);
                it->second.second = std::max(it->second.second, q);
            }
        };
        std::map<const PHINode *, char> tmpTag; // address used as key
        for (Argument &A : F.args())
            touch(&A, 0);
        for (BasicBlock &BB : F) {
            for (const Value *V : in[&BB])
                touch(V, br[&BB].first);
            for (const Value *V : out[&BB])
                touch(V, br[&BB].second);
            for (Instruction &I : BB) {
                if (auto *PN = dyn_cast<PHINode>(&I)) {
                    touch(PN, br[&BB].first);
                    touch(&tmpTag[PN], br[&BB].first);
                    for (unsigned k = 0; k < PN->getNumIncomingValues(); k++) {
                        unsigned e = br[PN->getIncomingBlock(k)].second;
                        touch(&tmpTag[PN], e);
                        if (slotted(PN->getIncomingValue(k)))
                            touch(PN->getIncomingValue(k), e);
                    }
                    continue;
                }
                if (slotted(&I))
                    touch(&I, pos[&I]);
                for (const Value *Op : I.operands())
                    if (slotted(Op))
                        touch(Op, pos[&I]);
            }
        }

        // First-fit coloring by interval start.
        struct Req { const Value *V; const PHINode *T; unsigned n, lo, hi; };
        std::vector<Req> reqs;
        for (Argument &A : F.args())
            reqs.push_back({&A, nullptr, sz(A.getType()), iv[&A].first, iv[&A].second});
        for (BasicBlock &BB : F)
            for (Instruction &I : BB) {
                if (!slotted(&I))
                    continue;
                auto r = iv.count(&I) ? iv[&I] : std::make_pair(pos[&I], pos[&I]);
                reqs.push_back({&I, nullptr, sz(I.getType()), r.first, r.second});
                if (auto *PN = dyn_cast<PHINode>(&I))
                    reqs.push_back({nullptr, PN, sz(I.getType()), iv[&tmpTag[PN]].first,
                                    iv[&tmpTag[PN]].second});
            }
        std::stable_sort(reqs.begin(), reqs.end(),
                         [](const Req &a, const Req &b) { return a.lo < b.lo; });
        struct Placed { unsigned off, n, hi; };
        std::vector<Placed> placed[2];
        unsigned top[2] = {base, xbase};
        for (Req &r : reqs) {
            bool x = r.n > SMALL || demote.count(F.getName().str());
            unsigned off = x ? xbase : base;
            for (bool moved = true; moved;) {
                moved = false;
                for (Placed &q : placed[x])
                    if (q.hi >= r.lo && off < q.off + q.n && q.off < off + r.n) {
                        off = q.off + q.n;
                        moved = true;
                    }
            }
            placed[x].push_back({off, r.n, r.hi});
            top[x] = std::max(top[x], off + r.n);
            std::string l;
            if (x) {
                l = "W" + std::to_string(xfslots.size());
                xfslots.push_back({l, &F, off});
                xlabels.insert(l);
            } else {
                l = "V" + std::to_string(fslots.size());
                fslots.push_back({l, &F, off});
            }
            if (r.V) {
                slot[r.V] = l;
                slotSize[r.V] = r.n;
            } else {
                phiTmp[r.T] = l;
            }
        }
        frameSize[&F] = top[0];
        xframeSize[&F] = top[1];
    }

    std::map<std::pair<char, unsigned>, unsigned> varShiftUses;
    bool needIcall = false;
    std::vector<std::string> hooks; // functions that get a register-preserving entry

    // Worst-case hardware stack bytes used by F and everything it calls
    // (2 per lcall; helpers do not call further).
    std::map<const Function *, unsigned> depthMemo;
    bool recursionInHook = false;
    unsigned stackDepth(const Function *F)
    {
        if (recursive.count(F)) {
            recursionInHook = true;
            return 0;
        }
        auto it = depthMemo.find(F);
        if (it != depthMemo.end())
            return it->second;
        unsigned d = 0;
        for (const BasicBlock &BB : *F)
            for (const Instruction &I : BB) {
                auto *CB = dyn_cast<CallBase>(&I);
                if (!CB)
                    continue;
                const Function *G = CB->getCalledFunction();
                if (G && G->isIntrinsic()) {
                    d = std::max(d, 2u); // possible helper call
                    continue;
                }
                unsigned extra = G ? 2 : 4; // indirect: lcall icall + lcall in _ind
                for (const Function *T : targets(CB))
                    d = std::max(d, extra + stackDepth(T));
            }
        // arithmetic helpers (mul/div/shift) are 2 bytes deep
        for (const BasicBlock &BB : *F)
            for (const Instruction &I : BB)
                if (isa<BinaryOperator>(I))
                    d = std::max(d, 2u);
        return depthMemo[F] = d;
    }

    void emitHookShim(const Function &F)
    {
        static const char *rs[] = {"r0", "r1", "r2", "r3", "r4", "r5", "r6", "r7"};
        L(fname.at(&F) + "_entry");
        E("push psw");
        E("push acc");
        E("push b");
        E("push dpl");
        E("push dph");
        for (const char *r : rs) {
            E(std::string("mov a,") + r);
            E("push acc");
        }
        E("lcall " + fname.at(&F));
        for (int i = 7; i >= 0; i--) {
            E("pop acc");
            E(std::string("mov ") + rs[i] + ",a");
        }
        E("pop dph");
        E("pop dpl");
        E("pop b");
        E("pop acc");
        E("pop psw");
        E("ret");
    }
    unsigned indArgs = 0, indRet = 0;

    // Local cleanups on the emitted text; labels act as barriers.
    static std::string peephole(const std::string &in)
    {
        std::vector<std::string> v;
        size_t p = 0;
        while (p < in.size()) {
            size_t e = in.find('\n', p);
            v.push_back(in.substr(p, e - p));
            p = e + 1;
        }
        auto ins = [](const std::string &l) { return !l.empty() && l[0] == '\t'; };
        for (bool ch = true; ch;) {
            ch = false;
            std::vector<std::string> o;
            for (size_t i = 0; i < v.size(); i++) {
                const std::string &l = v[i];
                if (l == "\tmov a,#0x00") { // same flags, one byte shorter
                    o.push_back("\tclr a");
                    ch = true;
                    continue;
                }
                if (l.rfind("\tmov ", 0) == 0) { // mov X,X
                    std::string ops = l.substr(5);
                    size_t c = ops.find(',');
                    if (c != std::string::npos && ops.substr(0, c) == ops.substr(c + 1)) {
                        ch = true;
                        continue;
                    }
                }
                if (!o.empty() && ins(o.back()) && ins(l)) {
                    const std::string &pr = o.back();
                    // mov X,a ; mov a,X  -> drop the reload
                    if (pr.rfind("\tmov ", 0) == 0 && pr.size() > 7 &&
                        pr.compare(pr.size() - 2, 2, ",a") == 0 &&
                        l == "\tmov a," + pr.substr(5, pr.size() - 7)) {
                        ch = true;
                        continue;
                    }
                    // mov a,X ; mov a,Y  -> first load is dead
                    if (pr.rfind("\tmov a,", 0) == 0 && l.rfind("\tmov a,", 0) == 0 &&
                        l.find(",@") == std::string::npos) {
                        o.back() = l;
                        ch = true;
                        continue;
                    }
                }
                // ljmp L ; L:  -> fall through
                if (l.rfind("\tljmp ", 0) == 0 && i + 1 < v.size() &&
                    v[i + 1] == l.substr(7) + ":") {
                    ch = true;
                    continue;
                }
                o.push_back(l);
            }
            v.swap(o);
        }
        std::string out;
        for (auto &l : v)
            out += l + "\n";
        return out;
    }

    void run(raw_ostream &os)
    {
        computeSCC();
        for (Function &F : M)
            for (BasicBlock &BB : F)
                for (Instruction &I : BB)
                    if (I.isShift() && !isa<ConstantInt>(I.getOperand(1))) {
                        char k = I.getOpcode() == Instruction::Shl    ? 'l'
                                 : I.getOpcode() == Instruction::LShr ? 'r'
                                                                      : 'a';
                        varShiftUses[{k, sz(I.getType())}]++;
                    }
        unsigned fi = 0, gi = 0;
        for (GlobalVariable &G : M.globals()) {
            if (G.isDeclaration())
                die("external global", &G);
            gname[&G] = "G" + std::to_string(gi++);
            if (G.isConstant() && (onlyLoaded(&G) || codeWin))
                inCode.insert(&G);
            else
                xseg.push_back({gname[&G], (unsigned)DL.getTypeAllocSize(G.getValueType())});
        }
        for (Function &F : M) {
            if (F.isDeclaration())
                continue;
            fname[&F] = F.hasLocalLinkage() ? "F" + std::to_string(fi++)
                                            : "_" + F.getName().str();
            unsigned bi = 0;
            for (BasicBlock &BB : F) {
                blab[&BB] = fname[&F] + "_B" + std::to_string(bi++);
                for (Instruction &I : BB)
                    if (auto *A = dyn_cast<AllocaInst>(&I)) {
                        auto *Sz = dyn_cast<ConstantInt>(A->getArraySize());
                        if (!Sz || recursive.count(&F) || &BB != &F.getEntryBlock()) {
                            dynAlloca.insert(A);
                            hasDyn.insert(&F);
                            continue;
                        }
                        aname[A] = "A" + std::to_string(aname.size());
                        xseg.push_back({aname[A], (unsigned)(DL.getTypeAllocSize(
                                                      A->getAllocatedType()) *
                                                  Sz->getZExtValue())});
                    }
            }
            allocFrame(F);
        }

        // _rs_init: copy global initializers into XDATA.
        for (GlobalVariable &G : M.globals()) {
            if (!inCode.count(&G))
                continue;
            unsigned n = DL.getTypeAllocSize(G.getValueType());
            std::vector<std::string> bytes(n, "#0x00");
            serialize(G.getInitializer(), bytes, 0);
            rodata += gname[&G] + ":\n";
            for (unsigned k = 0; k < n; k++)
                rodata += "\t.db " + bytes[k].substr(1) + "\n";
        }
        L("_rs_init");
        if (!hasDyn.empty() || !recursive.empty()) {
            E("mov SSP,#<SSTK");
            E("mov (SSP+1),#>SSTK");
        }
        for (GlobalVariable &G : M.globals()) {
            if (inCode.count(&G))
                continue;
            unsigned n = DL.getTypeAllocSize(G.getValueType());
            std::vector<std::string> bytes(n, "#0x00");
            serialize(G.getInitializer(), bytes, 0);
            E("mov dptr,#" + gname[&G]);
            for (unsigned k = 0; k < n; k++) {
                if (k)
                    E("inc dptr");
                E("mov a," + bytes[k]);
                E("movx @dptr,a");
            }
        }
        E("ret");

        for (Function &F : M) {
            if (F.isDeclaration())
                continue;
            if (F.hasAddressTaken()) {
                L(fname[&F] + "_ind");
                unsigned off = 0;
                for (Argument &A : F.args()) {
                    copyLabel(slot.at(&A), "IND+" + std::to_string(off), slotSize[&A]);
                    off += slotSize[&A];
                }
                indArgs = std::max(indArgs, off);
                E("lcall " + fname[&F]);
                if (!F.getReturnType()->isVoidTy()) {
                    unsigned n = sz(F.getReturnType());
                    copyLabel("INDR", fret[&F], n);
                    indRet = std::max(indRet, n);
                }
                E("ret");
            }
            L(fname[&F]);
            if (hasDyn.count(&F)) {
                E("mov " + spsave[&F] + ",SSP");
                E("mov (" + spsave[&F] + "+1),(SSP+1)");
            }
            for (BasicBlock &BB : F) {
                L(blab[&BB]);
                for (const PHINode &PN : BB.phis())
                    copyLabel(slot.at(&PN), phiTmp.at(&PN), slotSize[&PN]);
                for (Instruction &I : BB)
                    emitInst(I);
            }
        }

        for (auto [k, n] : need) {
            L(helperName(k, n));
            if (k == 'm') {
                mulHelper(n);
            } else if (k == 'd') {
                udivCore("RTA", "RTP", "RTB", n);
                E("ret");
            } else { // variable shift of RTA by r7
                std::string lp = nl(), done = nl();
                E("mov a,r7");
                E("jz " + done);
                L(lp);
                if (k == 'l')
                    shl1("RTA", n);
                else
                    shr1("RTA", n, k == 'a');
                loopBack(lp);
                L(done);
                E("ret");
            }
        }

        std::string hookInfo;
        for (const std::string &h : hooks) {
            const Function *F = M.getFunction(h);
            if (!F || F->isDeclaration() || !F->getFunctionType()->getReturnType()->isVoidTy() ||
                F->arg_size())
                die("hook must be a defined void(void) function: " + h);
            emitHookShim(*F);
            // shim saves 11 bytes; its own lcall into the function adds 2;
            // the caller's lcall into the shim adds 2 more.
            recursionInHook = false;
            unsigned d = stackDepth(F);
            hookInfo += "; hook " + fname.at(F) + "_entry: stack " + std::to_string(2 + 13 + 2 + d) +
                        (recursionInHook ? " bytes + 4 per recursion level (unbounded)" : " bytes") +
                        "\n";
        }
        emitSoftStackHelpers();
        emitWideHelpers();
        if (needIcall) {
            L("__t51_icall");
            E("clr a");
            E("jmp @a+dptr");
        }

        unsigned frm = layoutFrames();
        unsigned xfrm = layoutDomain(xframeSize, xframeOff);
        for (auto &[l, F, off] : fslots)
            equs.push_back({l, "FRM+" + std::to_string(frameOff[F] + off)});
        for (auto &[l, F, off] : xfslots)
            equs.push_back({l, "XFRM+" + std::to_string(xframeOff[F] + off)});
        for (const Function *F : recursive) {
            equs.push_back({"FB_" + fname.at(F), "FRM+" + std::to_string(frameOff[F])});
            equs.push_back({"XB_" + fname.at(F), "XFRM+" + std::to_string(xframeOff[F])});
        }
        scrMax = std::max(scrMax, 4 * rtN); // RT helpers overlay the scratch area

        os << "; generated by t51 (PoC), DATA: frames " << frm << " + scratch " << scrMax
           << " (helpers share scratch); XDATA frames " << xfrm << " bytes\n";
        os << hookInfo;
        os << "\t.module rs51\n\t.globl _rs_init\n";
        if (!needSS.empty() || needSSChk || !recursive.empty())
            os << "\t.globl __t51_trap_sstk\n\t.globl __t51_trap_hwstk\n";
        for (const std::string &h : hooks)
            os << "\t.globl _" << h << "_entry\n";
        for (auto &kv : fname)
            if (!kv.first->hasLocalLinkage())
                os << "\t.globl " << kv.second << "\n";
        os << "\t.area DSEG (DATA)\n";
        os << "FRM:\t.ds " << frm << "\n";
        os << "SCR:\t.ds " << scrMax << "\n";
        dataTotal = frm + scrMax + indArgs + std::max(indRet, 1u) + 2;
        bool ss = !needSS.empty() || !hasDyn.empty() || !recursive.empty();
        if (ss)
            os << "SSP:\t.ds 2\n";
        if (indArgs || indRet) {
            os << "IND:\t.ds " << indArgs << "\n";
            os << "INDR:\t.ds " << std::max(indRet, 1u) << "\n";
        }
        if (rtN) {
            const char *nm[] = {"RTA", "RTB", "RTP", "RTT"};
            for (unsigned i = 0; i < 4; i++)
                os << nm[i] << " = SCR+" << i * rtN << "\n";
        }
        for (auto &[l, e] : equs)
            os << l << " = " << e << "\n";
        os << "\t.area XSEG (XDATA)\n";
        os << "XFRM:\t.ds " << xfrm << "\n";
        if (ss)
            os << "SSTK:\t.ds " << sstackSize << "\n";
        for (auto &p : xseg)
            os << p.first << ":\t.ds " << p.second << "\n";
        os << "\t.area CSEG (CODE)\n" << peephole(text);
        // with -code-window the constants must be linked at/above the window
        os << "\t.area " << (codeWin ? "T51C" : "CONST") << " (CODE)\n" << rodata;
    }
};

// ---------------------------------------------------------------------------
// Soft-float lowering: FP instructions become calls into the runtime module
// (compiler-rt builtins + t51 helpers, built for the same IR target), sign
// operations become integer bit operations. Runs on the runtime too.

static Function *rtFn(Module &M, const std::string &name)
{
    Function *F = M.getFunction(name);
    if (!F)
        if (GlobalAlias *A = M.getNamedAlias(name))
            F = dyn_cast<Function>(A->getAliaseeObject());
    if (!F || F->isDeclaration())
        die("soft-float runtime function missing: " + name + " (pass -rt=rt51.bc)");
    return F;
}

static bool sdccF32 = false; // -f32=sdcc: f32 arithmetic via SDCC's libfloat

// Declaration of an SDCC library routine; t51 emits its __reentrant ABI.
static Function *sdccFn(Module &M, const std::string &name, Type *Ret, std::vector<Type *> Args)
{
    FunctionType *FT = FunctionType::get(Ret, Args, false);
    return cast<Function>(M.getOrInsertFunction("__t51sdcc_" + name, FT).getCallee());
}

static bool lowerFPOnce(Module &M)
{
    std::vector<Instruction *> work;
    for (Function &F : M)
        for (BasicBlock &BB : F)
            for (Instruction &I : BB) {
                bool fp = I.getType()->isFloatingPointTy();
                for (Value *Op : I.operands())
                    fp |= Op->getType()->isFloatingPointTy();
                if (!fp)
                    continue;
                switch (I.getOpcode()) {
                case Instruction::Load:
                case Instruction::Store:
                case Instruction::PHI:
                case Instruction::Select:
                case Instruction::BitCast:
                case Instruction::Ret:
                case Instruction::ExtractValue:
                case Instruction::InsertValue:
                    continue; // byte-level, handled by the code generator
                case Instruction::Call:
                    if (auto *CI = dyn_cast<CallInst>(&I)) {
                        Function *G = CI->getCalledFunction();
                        if (!G || !G->isIntrinsic())
                            continue; // ordinary call passing FP values
                    }
                    break;
                default:
                    break;
                }
                work.push_back(&I);
            }
    for (Instruction *I : work) {
        IRBuilder<> Bd(I);
        Type *T = I->getType();
        auto suf = [&](Type *FT) -> std::string {
            if (FT->isFloatTy())
                return "sf";
            if (FT->isDoubleTy())
                return "df";
            die("unsupported FP type", I);
        };
        auto intTy = [&](Type *FT) { return Bd.getIntNTy(FT->getPrimitiveSizeInBits()); };
        auto call = [&](const std::string &n, std::vector<Value *> args) -> Value * {
            Function *F = rtFn(M, n);
            for (unsigned k = 0; k < args.size(); k++)
                if (args[k]->getType() != F->getArg(k)->getType())
                    args[k] = Bd.CreateBitOrPointerCast(args[k], F->getArg(k)->getType());
            return Bd.CreateCall(F, args);
        };
        Value *R = nullptr;
        unsigned op = I->getOpcode();
        if (op == Instruction::FNeg) {
            Type *IT = intTy(T);
            Value *x = Bd.CreateBitCast(I->getOperand(0), IT);
            R = Bd.CreateBitCast(Bd.CreateXor(x, APInt::getSignMask(IT->getIntegerBitWidth())), T);
        } else if (sdccF32 && T->isFloatTy() &&
                   (op == Instruction::FAdd || op == Instruction::FSub ||
                    op == Instruction::FDiv)) { // SDCC __fsmul rounds differently: compiler-rt
            const char *nm = op == Instruction::FAdd   ? "fsadd"
                             : op == Instruction::FSub ? "fssub"
                             : op == Instruction::FMul ? "fsmul"
                                                       : "fsdiv";
            R = Bd.CreateCall(sdccFn(M, nm, T, {T, T}), {I->getOperand(0), I->getOperand(1)});
        } else if (sdccF32 && (op == Instruction::FPToSI || op == Instruction::FPToUI) &&
                   I->getOperand(0)->getType()->isFloatTy() && T->getIntegerBitWidth() <= 32) {
            Type *I32 = Bd.getInt32Ty();
            Value *r = Bd.CreateCall(
                sdccFn(M, op == Instruction::FPToSI ? "fs2slong" : "fs2ulong", I32,
                       {I->getOperand(0)->getType()}),
                {I->getOperand(0)});
            R = Bd.CreateTrunc(r, T);
        } else if (sdccF32 && (op == Instruction::SIToFP || op == Instruction::UIToFP) &&
                   T->isFloatTy() && I->getOperand(0)->getType()->getIntegerBitWidth() <= 32) {
            bool sg = op == Instruction::SIToFP;
            Value *x = sg ? Bd.CreateSExt(I->getOperand(0), Bd.getInt32Ty())
                          : Bd.CreateZExt(I->getOperand(0), Bd.getInt32Ty());
            R = Bd.CreateCall(sdccFn(M, sg ? "slong2fs" : "ulong2fs", T, {Bd.getInt32Ty()}), {x});
        } else if (op == Instruction::FAdd || op == Instruction::FSub || op == Instruction::FMul ||
                   op == Instruction::FDiv) {
            const char *nm = op == Instruction::FAdd   ? "__add"
                             : op == Instruction::FSub ? "__sub"
                             : op == Instruction::FMul ? "__mul"
                                                       : "__div";
            R = call(std::string(nm) + suf(T) + "3", {I->getOperand(0), I->getOperand(1)});
        } else if (op == Instruction::FRem) {
            R = call(T->isFloatTy() ? "__t51_fmodf" : "__t51_fmod",
                     {I->getOperand(0), I->getOperand(1)});
        } else if (op == Instruction::FCmp) {
            auto *C = cast<FCmpInst>(I);
            Value *a = C->getOperand(0), *b = C->getOperand(1);
            std::string sf = suf(a->getType());
            auto cmp = [&](const std::string &f, CmpInst::Predicate p) {
                Value *r = call("__" + f + sf + "2", {a, b});
                return Bd.CreateICmp(p, r, ConstantInt::get(r->getType(), 0));
            };
            switch (C->getPredicate()) {
            case CmpInst::FCMP_FALSE: R = Bd.getFalse(); break;
            case CmpInst::FCMP_TRUE: R = Bd.getTrue(); break;
            case CmpInst::FCMP_OEQ: R = cmp("eq", CmpInst::ICMP_EQ); break;
            case CmpInst::FCMP_UNE: R = cmp("ne", CmpInst::ICMP_NE); break;
            case CmpInst::FCMP_OLT: R = cmp("lt", CmpInst::ICMP_SLT); break;
            case CmpInst::FCMP_OLE: R = cmp("le", CmpInst::ICMP_SLE); break;
            case CmpInst::FCMP_OGT: R = cmp("gt", CmpInst::ICMP_SGT); break;
            case CmpInst::FCMP_OGE: R = cmp("ge", CmpInst::ICMP_SGE); break;
            case CmpInst::FCMP_ULT: R = cmp("ge", CmpInst::ICMP_SLT); break;
            case CmpInst::FCMP_ULE: R = cmp("gt", CmpInst::ICMP_SLE); break;
            case CmpInst::FCMP_UGT: R = cmp("le", CmpInst::ICMP_SGT); break;
            case CmpInst::FCMP_UGE: R = cmp("lt", CmpInst::ICMP_SGE); break;
            case CmpInst::FCMP_ORD: R = cmp("unord", CmpInst::ICMP_EQ); break;
            case CmpInst::FCMP_UNO: R = cmp("unord", CmpInst::ICMP_NE); break;
            case CmpInst::FCMP_ONE:
                R = Bd.CreateAnd(cmp("unord", CmpInst::ICMP_EQ), cmp("ne", CmpInst::ICMP_NE));
                break;
            case CmpInst::FCMP_UEQ:
                R = Bd.CreateOr(cmp("unord", CmpInst::ICMP_NE), cmp("eq", CmpInst::ICMP_EQ));
                break;
            default: die("fcmp predicate", I);
            }
        } else if (op == Instruction::FPToSI || op == Instruction::FPToUI) {
            bool sg = op == Instruction::FPToSI;
            unsigned w = T->getIntegerBitWidth();
            std::string sf = suf(I->getOperand(0)->getType());
            if (w > 64)
                die("FP to integer wider than 64 bits", I);
            std::string n = std::string(sg ? "__fix" : "__fixuns") + sf + (w > 32 ? "di" : "si");
            Value *r = call(n, {I->getOperand(0)});
            R = Bd.CreateTrunc(r, T);
        } else if (op == Instruction::SIToFP || op == Instruction::UIToFP) {
            bool sg = op == Instruction::SIToFP;
            Value *x = I->getOperand(0);
            unsigned w = x->getType()->getIntegerBitWidth();
            if (w > 64)
                die("integer wider than 64 bits to FP", I);
            Type *W = Bd.getIntNTy(w > 32 ? 64 : 32);
            x = sg ? Bd.CreateSExt(x, W) : Bd.CreateZExt(x, W);
            std::string n = std::string(sg ? "__float" : "__floatun") + (w > 32 ? "di" : "si") + suf(T);
            R = call(n, {x});
        } else if (op == Instruction::FPExt) {
            R = call("__extendsfdf2", {I->getOperand(0)});
        } else if (op == Instruction::FPTrunc) {
            R = call("__truncdfsf2", {I->getOperand(0)});
        } else if (auto *CI = dyn_cast<CallInst>(I)) {
            Function *G = CI->getCalledFunction();
            Value *a = CI->getArgOperand(0);
            switch (G->getIntrinsicID()) {
            case Intrinsic::fabs: {
                Type *IT = intTy(T);
                Value *x = Bd.CreateBitCast(a, IT);
                R = Bd.CreateBitCast(
                    Bd.CreateAnd(x, ~APInt::getSignMask(IT->getIntegerBitWidth())), T);
                break;
            }
            case Intrinsic::copysign: {
                Type *IT = intTy(T);
                APInt sm = APInt::getSignMask(IT->getIntegerBitWidth());
                Value *m = Bd.CreateAnd(Bd.CreateBitCast(a, IT), ~sm);
                Value *sg = Bd.CreateAnd(Bd.CreateBitCast(CI->getArgOperand(1), IT), sm);
                R = Bd.CreateBitCast(Bd.CreateOr(m, sg), T);
                break;
            }
            case Intrinsic::fmuladd: // may be fused or not: use separate rounding
                R = Bd.CreateFAdd(Bd.CreateFMul(a, CI->getArgOperand(1)), CI->getArgOperand(2));
                break;
            case Intrinsic::fptosi_sat:
            case Intrinsic::fptoui_sat: {
                unsigned w = T->getIntegerBitWidth();
                if (w != 8 && w != 16 && w != 32 && w != 64)
                    die("saturating FP conversion width", I);
                bool sg = G->getIntrinsicID() == Intrinsic::fptosi_sat;
                std::string src = a->getType()->isFloatTy() ? "f32" : "f64";
                R = call(std::string("__t51_fpto") + (sg ? "s" : "u") + "i_sat_i" +
                             std::to_string(w) + "_" + src,
                         {a});
                break;
            }
            case Intrinsic::sqrt:
            case Intrinsic::floor:
            case Intrinsic::ceil:
            case Intrinsic::trunc:
            case Intrinsic::round:
            case Intrinsic::roundeven:
            case Intrinsic::rint:
            case Intrinsic::nearbyint: {
                static const std::map<Intrinsic::ID, const char *> nm = {
                    {Intrinsic::sqrt, "sqrt"},       {Intrinsic::floor, "floor"},
                    {Intrinsic::ceil, "ceil"},       {Intrinsic::trunc, "trunc"},
                    {Intrinsic::round, "round"},     {Intrinsic::roundeven, "rint"},
                    {Intrinsic::rint, "rint"},       {Intrinsic::nearbyint, "rint"}};
                R = call(std::string("__t51_") + nm.at(G->getIntrinsicID()) +
                             (T->isFloatTy() ? "f" : ""),
                         {a});
                break;
            }
            case Intrinsic::minnum:
            case Intrinsic::maxnum: { // NaN operand loses
                bool mn = G->getIntrinsicID() == Intrinsic::minnum;
                Value *b = CI->getArgOperand(1);
                Value *pick = mn ? Bd.CreateFCmpOLT(a, b) : Bd.CreateFCmpOGT(a, b);
                Value *r = Bd.CreateSelect(pick, a, b);
                R = Bd.CreateSelect(Bd.CreateFCmpUNO(b, b), a, r);
                break;
            }
            default:
                die("unsupported FP intrinsic (libm function?)", I);
            }
        } else {
            die("unsupported FP instruction", I);
        }
        I->replaceAllUsesWith(R);
        I->eraseFromParent();
    }
    return !work.empty();
}

// Atomics on a single-core 8051: interrupts off around a plain read-modify-write.
static void lowerAtomics(Module &M)
{
    const DataLayout &DL0 = M.getDataLayout();
    std::vector<Instruction *> work;
    for (Function &F : M)
        for (BasicBlock &BB : F)
            for (Instruction &I : BB)
                if (isa<AtomicRMWInst>(I) || isa<AtomicCmpXchgInst>(I) || isa<FenceInst>(I) ||
                    (isa<LoadInst>(I) && cast<LoadInst>(I).isAtomic()) ||
                    (isa<StoreInst>(I) && cast<StoreInst>(I).isAtomic()))
                    work.push_back(&I);
    std::vector<CallInst *> libcalls;
    for (Function &F : M)
        for (BasicBlock &BB : F)
            for (Instruction &I : BB)
                if (auto *CI = dyn_cast<CallInst>(&I))
                    if (Function *G = CI->getCalledFunction())
                        if (G->isDeclaration() && G->getName().starts_with("__atomic_"))
                            libcalls.push_back(CI);
    if (work.empty() && libcalls.empty())
        return;
    LLVMContext &C = M.getContext();
    Type *I8 = Type::getInt8Ty(C);
    FunctionCallee off = M.getOrInsertFunction("__t51irq_off", I8);
    FunctionCallee on = M.getOrInsertFunction("__t51irq_restore", Type::getVoidTy(C), I8);
    (void)DL0;
    // libatomic entry points: generic (size, pointers) and sized (_1/_2/_4/_8)
    const DataLayout &DL = M.getDataLayout();
    for (CallInst *CI : libcalls) {
        IRBuilder<> Bd(CI);
        std::string n = CI->getCalledFunction()->getName().str().substr(9); // after "__atomic_"
        auto arg = [&](unsigned i) { return CI->getArgOperand(i); };
        Value *sv = Bd.CreateCall(off);
        Value *R = nullptr;
        unsigned w = 0;
        size_t us = n.rfind('_');
        if (us != std::string::npos && isdigit((unsigned char)n[us + 1])) {
            w = std::stoul(n.substr(us + 1));
            n = n.substr(0, us);
        }
        if (!w) { // generic forms: first argument is the size in bytes
            Value *size = arg(0);
            if (n == "load")
                Bd.CreateMemCpy(arg(2), MaybeAlign(1), arg(1), MaybeAlign(1), size);
            else if (n == "store")
                Bd.CreateMemCpy(arg(1), MaybeAlign(1), arg(2), MaybeAlign(1), size);
            else if (n == "exchange") {
                Bd.CreateMemCpy(arg(3), MaybeAlign(1), arg(1), MaybeAlign(1), size);
                Bd.CreateMemCpy(arg(1), MaybeAlign(1), arg(2), MaybeAlign(1), size);
            } else if (n == "compare_exchange") {
                auto *K = dyn_cast<ConstantInt>(size);
                if (!K || K->getZExtValue() > 16)
                    die("generic atomic compare_exchange needs a small constant size", CI);
                Type *IT = Bd.getIntNTy(8 * K->getZExtValue());
                Value *cur = Bd.CreateLoad(IT, arg(1)), *exp = Bd.CreateLoad(IT, arg(2));
                Value *des = Bd.CreateLoad(IT, arg(3));
                Value *eq = Bd.CreateICmpEQ(cur, exp);
                Bd.CreateStore(Bd.CreateSelect(eq, des, cur), arg(1));
                Bd.CreateStore(cur, arg(2)); // equal: unchanged; else: actual value
                R = Bd.CreateZExt(eq, CI->getType());
            } else
                die("unsupported libatomic call", CI);
        } else {
            Type *IT = Bd.getIntNTy(8 * w);
            Value *P = arg(0);
            Value *old = nullptr;
            if (n != "store")
                old = Bd.CreateLoad(IT, P);
            auto rmw = [&](const std::string &op, Value *a, Value *b) -> Value * {
                if (op == "add") return Bd.CreateAdd(a, b);
                if (op == "sub") return Bd.CreateSub(a, b);
                if (op == "and") return Bd.CreateAnd(a, b);
                if (op == "or") return Bd.CreateOr(a, b);
                if (op == "xor") return Bd.CreateXor(a, b);
                if (op == "nand") return Bd.CreateNot(Bd.CreateAnd(a, b));
                die("unsupported libatomic operation " + op, CI);
            };
            if (n == "load")
                R = old;
            else if (n == "store")
                Bd.CreateStore(Bd.CreateTruncOrBitCast(arg(1), IT), P);
            else if (n == "exchange") {
                Bd.CreateStore(Bd.CreateTruncOrBitCast(arg(1), IT), P);
                R = old;
            } else if (n == "compare_exchange") {
                Value *exp = Bd.CreateLoad(IT, arg(1));
                Value *eq = Bd.CreateICmpEQ(old, exp);
                Bd.CreateStore(Bd.CreateSelect(eq, Bd.CreateTruncOrBitCast(arg(2), IT), old), P);
                Bd.CreateStore(old, arg(1));
                R = Bd.CreateZExt(eq, CI->getType());
            } else if (n.rfind("fetch_", 0) == 0) {
                Bd.CreateStore(rmw(n.substr(6), old, Bd.CreateTruncOrBitCast(arg(1), IT)), P);
                R = old;
            } else if (n.size() > 6 && n.substr(n.size() - 6) == "_fetch") {
                Value *nv = rmw(n.substr(0, n.size() - 6), old, Bd.CreateTruncOrBitCast(arg(1), IT));
                Bd.CreateStore(nv, P);
                R = nv;
            } else
                die("unsupported libatomic call", CI);
            if (R && R->getType() != CI->getType())
                R = Bd.CreateZExtOrTrunc(R, CI->getType());
        }
        Bd.CreateCall(on, {sv});
        if (R)
            CI->replaceAllUsesWith(R);
        CI->eraseFromParent();
    }
    for (Instruction *I : work) {
        IRBuilder<> Bd(I);
        if (isa<FenceInst>(I)) { // single core: nothing to order
            I->eraseFromParent();
            continue;
        }
        if (auto *L = dyn_cast<LoadInst>(I)) {
            L->setAtomic(AtomicOrdering::NotAtomic);
            if (M.getDataLayout().getTypeStoreSize(L->getType()) > 1) {
                Value *sv = Bd.CreateCall(off);
                IRBuilder<> After(L->getNextNode());
                After.CreateCall(on, {sv});
            }
            continue;
        }
        if (auto *S = dyn_cast<StoreInst>(I)) {
            S->setAtomic(AtomicOrdering::NotAtomic);
            if (M.getDataLayout().getTypeStoreSize(S->getValueOperand()->getType()) > 1) {
                Value *sv = Bd.CreateCall(off);
                IRBuilder<> After(S->getNextNode());
                After.CreateCall(on, {sv});
            }
            continue;
        }
        Value *sv = Bd.CreateCall(off);
        if (auto *R = dyn_cast<AtomicRMWInst>(I)) {
            Value *P = R->getPointerOperand(), *V = R->getValOperand();
            Value *old = Bd.CreateLoad(V->getType(), P);
            Value *nv = nullptr;
            switch (R->getOperation()) {
            case AtomicRMWInst::Xchg: nv = V; break;
            case AtomicRMWInst::Add: nv = Bd.CreateAdd(old, V); break;
            case AtomicRMWInst::Sub: nv = Bd.CreateSub(old, V); break;
            case AtomicRMWInst::And: nv = Bd.CreateAnd(old, V); break;
            case AtomicRMWInst::Or: nv = Bd.CreateOr(old, V); break;
            case AtomicRMWInst::Xor: nv = Bd.CreateXor(old, V); break;
            case AtomicRMWInst::Nand: nv = Bd.CreateNot(Bd.CreateAnd(old, V)); break;
            case AtomicRMWInst::Max: nv = Bd.CreateSelect(Bd.CreateICmpSGT(old, V), old, V); break;
            case AtomicRMWInst::Min: nv = Bd.CreateSelect(Bd.CreateICmpSLT(old, V), old, V); break;
            case AtomicRMWInst::UMax: nv = Bd.CreateSelect(Bd.CreateICmpUGT(old, V), old, V); break;
            case AtomicRMWInst::UMin: nv = Bd.CreateSelect(Bd.CreateICmpULT(old, V), old, V); break;
            default: die("unsupported atomicrmw operation", I);
            }
            Bd.CreateStore(nv, P);
            Bd.CreateCall(on, {sv});
            R->replaceAllUsesWith(old);
            R->eraseFromParent();
            continue;
        }
        auto *X = cast<AtomicCmpXchgInst>(I);
        Value *P = X->getPointerOperand();
        Value *old = Bd.CreateLoad(X->getNewValOperand()->getType(), P);
        Value *eq = Bd.CreateICmpEQ(old, X->getCompareOperand());
        Bd.CreateStore(Bd.CreateSelect(eq, X->getNewValOperand(), old), P);
        Bd.CreateCall(on, {sv});
        for (User *U : make_early_inc_range(X->users())) {
            auto *EV = dyn_cast<ExtractValueInst>(U);
            if (!EV || EV->getNumIndices() != 1)
                die("cmpxchg result used as an aggregate", U);
            EV->replaceAllUsesWith(EV->getIndices()[0] == 0 ? old : eq);
            EV->eraseFromParent();
        }
        X->eraseFromParent();
    }
}

// Element-wise vector operations become scalar ones; what remains (vector
// values, insert/extract/shuffle with constant indices) is handled as bytes.
static void scalarize(Module &M)
{
    bool any = false;
    for (Function &F : M)
        for (BasicBlock &BB : F)
            for (Instruction &I : BB) {
                any |= I.getType()->isVectorTy();
                for (Value *Op : I.operands())
                    any |= Op->getType()->isVectorTy();
            }
    if (!any)
        return;
    LoopAnalysisManager LAM;
    FunctionAnalysisManager FAM;
    CGSCCAnalysisManager CGAM;
    ModuleAnalysisManager MAM;
    PassBuilder PB;
    PB.registerModuleAnalyses(MAM);
    PB.registerCGSCCAnalyses(CGAM);
    PB.registerFunctionAnalyses(FAM);
    PB.registerLoopAnalyses(LAM);
    PB.crossRegisterProxies(LAM, FAM, CGAM, MAM);
    ScalarizerPassOptions O;
    O.ScalarizeLoadStore = true;
    FunctionPassManager FPM;
    FPM.addPass(ScalarizerPass(O));
    ModulePassManager MPM;
    MPM.addPass(createModuleToFunctionPassAdaptor(std::move(FPM)));
    MPM.run(M, MAM);
}

static void softFloat(Module &M, const char *rtPath, LLVMContext &Ctx)
{
    bool anyFP = false;
    for (Function &F : M)
        for (BasicBlock &BB : F)
            for (Instruction &I : BB) {
                anyFP |= I.getType()->isFloatingPointTy();
                for (Value *Op : I.operands())
                    anyFP |= Op->getType()->isFloatingPointTy();
            }
    if (!anyFP)
        return;
    if (!rtPath)
        die("module uses floating point: pass -rt=rt51.bc");
    SMDiagnostic Err;
    std::unique_ptr<Module> RT = parseIRFile(rtPath, Err, Ctx);
    if (!RT) {
        Err.print("t51", errs());
        exit(1);
    }
    RT->setDataLayout(M.getDataLayout());
    RT->setTargetTriple(M.getTargetTriple());
    std::set<std::string> rtNames;
    for (Function &F : *RT)
        if (!F.isDeclaration())
            rtNames.insert(F.getName().str());
    if (Linker::linkModules(M, std::move(RT)))
        die("linking the soft-float runtime failed");
    for (const std::string &n : rtNames)
        if (Function *F = M.getFunction(n))
            F->setLinkage(GlobalValue::InternalLinkage);
    for (GlobalVariable &G : M.globals())
        if (G.hasExternalLinkage() && !G.isDeclaration() && G.getName().starts_with("__"))
            G.setLinkage(GlobalValue::InternalLinkage);
    // libm entry points that the runtime implements
    for (auto [libm, ours] : {std::pair<const char *, const char *>{"fmodf", "__t51_fmodf"},
                              {"fmod", "__t51_fmod"},           {"sqrtf", "__t51_sqrtf"},
                              {"sqrt", "__t51_sqrt"},           {"floorf", "__t51_floorf"},
                              {"floor", "__t51_floor"},         {"ceilf", "__t51_ceilf"},
                              {"ceil", "__t51_ceil"},           {"truncf", "__t51_truncf"},
                              {"trunc", "__t51_trunc"},         {"roundf", "__t51_roundf"},
                              {"round", "__t51_round"},         {"rintf", "__t51_rintf"},
                              {"rint", "__t51_rint"},           {"nearbyintf", "__t51_rintf"},
                              {"nearbyint", "__t51_rint"},      {"roundevenf", "__t51_rintf"},
                              {"roundeven", "__t51_rint"}})
        if (Function *D = M.getFunction(libm))
            if (D->isDeclaration()) {
                D->replaceAllUsesWith(rtFn(M, ours));
                D->eraseFromParent();
            }
    while (lowerFPOnce(M))
        ;
    for (GlobalAlias &A : make_early_inc_range(M.aliases())) { // calls now go to aliasees
        if (!A.use_empty())
            A.replaceAllUsesWith(A.getAliasee());
        A.eraseFromParent();
    }
    // drop runtime functions nobody calls
    for (bool ch = true; ch;) {
        ch = false;
        for (Function &F : make_early_inc_range(M))
            if (F.hasLocalLinkage() && F.use_empty()) {
                F.eraseFromParent();
                ch = true;
            }
    }
}

int main(int argc, char **argv)
{
    std::vector<std::string> hooks;
    const char *in = nullptr, *rtPath = nullptr;
    unsigned dataLimit = 100; // DSEG bytes for t51 (frames, scratch, IND, SSP)
    unsigned codeWin = 0, sstack = 1024, hwMargin = 32;
    for (int i = 1; i < argc; i++) {
        std::string a = argv[i];
        if (a.rfind("-hook=", 0) == 0)
            hooks.push_back(a.substr(6));
        else if (a.rfind("-rt=", 0) == 0)
            rtPath = argv[i] + 4;
        else if (a.rfind("-sstack=", 0) == 0)
            sstack = std::stoul(a.substr(8), nullptr, 0);
        else if (a.rfind("-hw-margin=", 0) == 0)
            hwMargin = std::stoul(a.substr(11), nullptr, 0);
        else if (a == "-f32=sdcc")
            sdccF32 = true;
        else if (a.rfind("-code-window=", 0) == 0)
            codeWin = std::stoul(a.substr(13), nullptr, 0);
        else if (a.rfind("-data-limit=", 0) == 0)
            dataLimit = std::stoul(a.substr(12), nullptr, 0);
        else if (!in)
            in = argv[i];
        else
            in = nullptr, i = argc;
    }
    if (!in) {
        errs() << "usage: t51 [-hook=fn]... [-rt=rt51.bc] in.ll > out.asm\n";
        return 2;
    }
    LLVMContext Ctx;
    SMDiagnostic Err;
    std::unique_ptr<Module> M = parseIRFile(in, Err, Ctx);
    if (!M) {
        Err.print("t51", errs());
        return 1;
    }
    lowerAtomics(*M);
    scalarize(*M);
    softFloat(*M, rtPath, Ctx);
    // Generate; while DATA is over budget, move the largest DATA frame to XDATA.
    std::set<std::string> demote;
    for (;;) {
        Gen G(*M, demote);
        G.hooks = hooks;
        G.codeWin = codeWin;
        G.sstackSize = sstack;
        G.hwMargin = hwMargin;
        std::string out;
        raw_string_ostream os(out);
        G.run(os);
        os.flush();
        if (G.dataTotal <= dataLimit) {
            outs() << out;
            break;
        }
        const Function *best = nullptr;
        for (auto &kv : G.frameSize)
            if (!demote.count(kv.first->getName().str()) && kv.second > 2 &&
                (!best || kv.second > G.frameSize[best]))
                best = kv.first;
        if (!best)
            die("DATA over budget (" + std::to_string(G.dataTotal) + " > " +
                std::to_string(dataLimit) + ") even with all frames in XDATA");
        errs() << "t51: DATA " << G.dataTotal << " > " << dataLimit << ", frame of "
               << best->getName() << " -> XDATA\n";
        demote.insert(best->getName().str());
    }
    return 0;
}
