import java.lang.classfile.*;
import java.lang.classfile.instruction.OperatorInstruction;
import java.lang.classfile.instruction.BranchInstruction;
import java.lang.classfile.instruction.LookupSwitchInstruction;
import java.lang.classfile.instruction.TableSwitchInstruction;
import java.lang.classfile.instruction.SwitchCase;
import java.lang.classfile.instruction.NewObjectInstruction;
import java.lang.classfile.instruction.NewReferenceArrayInstruction;
import java.lang.classfile.instruction.NewPrimitiveArrayInstruction;
import java.lang.classfile.instruction.NewMultiArrayInstruction;
import java.lang.classfile.instruction.FieldInstruction;
import java.lang.classfile.instruction.InvokeInstruction;
import java.lang.classfile.instruction.InvokeDynamicInstruction;
import java.lang.classfile.instruction.LineNumber;
import java.util.List;
import java.lang.constant.*;
import java.util.Arrays;
import static java.lang.classfile.ClassFile.*;
import static java.lang.constant.ConstantDescs.*;

public class CodeBuildProbe {
    static final int PUBLIC_STATIC = ACC_PUBLIC | ACC_STATIC;
    static void debugOptions(ClassFile cf) {
        byte[] bytes = cf.build(ClassDesc.of("DebugOptions"), b ->
                b.withMethodBody("identity", MethodTypeDesc.of(CD_int, CD_int), PUBLIC_STATIC, c -> {
                    c.localVariable(0, "x", CD_int, c.startLabel(), c.endLabel());
                    c.lineNumber(37).iload(0).ireturn();
                }));
        System.out.println(Arrays.toString(bytes));
    }
    public static void main(String[] args) {
        ClassFile cf = ClassFile.of();
        byte[] result = cf.build(ClassDesc.of("GeneratedMath"), b -> {
            b.withMethodBody("calculate", MethodTypeDesc.ofDescriptor("(JI)J"), PUBLIC_STATIC, c -> {
                if (c.parameterSlot(0) != 0 || c.parameterSlot(1) != 2) throw new AssertionError();
                int tmp = c.allocateLocal(TypeKind.LONG);
                if (tmp != 3 || c.allocateLocal(TypeKind.DOUBLE) != 5) throw new AssertionError();
                c.lload(0).iload(2).i2l().ladd().lstore(tmp);
                c.lload(tmp).bipush(-9).i2l().with(OperatorInstruction.of(Opcode.LMUL)).lreturn();
            });
            b.withMethod("wide", MethodTypeDesc.ofDescriptor("(I)I"), PUBLIC_STATIC, m -> {
                m.withCode(c -> c.iload(0).istore(256).iinc(256, -300).iload(256).sipush(500).iadd().ireturn());
            });
            var pool = b.constantPool();
            b.withMethodBody(pool.utf8Entry("twice"), pool.utf8Entry("(D)D"), PUBLIC_STATIC,
                    c -> c.dload(0).dup2().dadd().dreturn());
            b.withMethodBody("array", MethodTypeDesc.ofDescriptor("([I)I"), PUBLIC_STATIC,
                    c -> c.aload(0).iconst_0().iaload().ireturn());
            b.withMethodBody("self", MethodTypeDesc.ofDescriptor("()Ljava/lang/Object;"), ACC_PUBLIC,
                    c -> c.aload(c.receiverSlot()).areturn());
            var owner = ClassDesc.of("GeneratedMath");
            var ctor = MethodTypeDesc.of(CD_void, CD_long);
            b.withField("value", CD_long, ACC_PRIVATE | ACC_FINAL);
            b.withMethodBody("<init>", ctor, ACC_PUBLIC, c -> c.aload(0)
                    .invokespecial(CD_Object, "<init>", MethodTypeDesc.of(CD_void))
                    .aload(0).lload(1).putfield(owner, "value", CD_long).return_());
            b.withMethodBody("create", MethodTypeDesc.of(CD_long), PUBLIC_STATIC,
                    c -> c.new_(owner).dup().loadConstant(9000000000L).invokespecial(owner, "<init>", ctor)
                            .getfield(owner, "value", CD_long).lreturn());
            b.withMethodBody("constants", MethodTypeDesc.of(CD_int), PUBLIC_STATIC,
                    c -> c.loadConstant(-1).loadConstant(40).iadd().loadConstant(600).iadd()
                            .loadConstant(80000).iadd().loadConstant(2f).f2i().iadd()
                            .loadConstant(-0.0).d2i().iadd().ireturn());
            b.withMethodBody("text", MethodTypeDesc.of(CD_int), PUBLIC_STATIC,
                    c -> c.ldc("abc").invokeinterface(ClassDesc.of("java.lang.CharSequence"),
                            "length", MethodTypeDesc.of(CD_int)).ireturn());
            b.withMethodBody("call", MethodTypeDesc.of(CD_double), PUBLIC_STATIC,
                    c -> c.loadConstant(5.5).invokestatic(owner, "twice",
                            MethodTypeDesc.of(CD_double, CD_double)).dreturn());
            var concat = ofCallsiteBootstrap(ClassDesc.of("java.lang.invoke.StringConcatFactory"),
                    "makeConcat", CD_CallSite);
            var site = DynamicCallSiteDesc.of(concat, "makeConcat", MethodTypeDesc.of(CD_String, CD_int));
            b.withMethodBody("format", MethodTypeDesc.of(CD_String, CD_int), PUBLIC_STATIC,
                    c -> c.iload(0).invokedynamic(site).areturn());
            var unary = MethodTypeDesc.of(CD_int, CD_int);
            b.withMethodBody("members", MethodTypeDesc.of(CD_long), PUBLIC_STATIC, c -> {
                var value = pool.fieldRefEntry(owner, "value", CD_long);
                var init = pool.methodRefEntry(owner, "<init>", ctor);
                c.new_(owner).dup().lconst_1().invoke(Opcode.INVOKESPECIAL, init)
                        .dup().fieldAccess(Opcode.GETFIELD, owner, "value", CD_long)
                        .dup2_x1().pop2().with(FieldInstruction.of(Opcode.GETFIELD, value)).ladd()
                        .ldc("test").invoke(Opcode.INVOKEINTERFACE, ClassDesc.of("java.lang.CharSequence"),
                                "length", MethodTypeDesc.of(CD_int), true).i2l().ladd().lreturn();
            });
            b.withMethodBody("calls", unary, PUBLIC_STATIC, c -> {
                var length = pool.interfaceMethodRefEntry(ClassDesc.of("java.lang.CharSequence"),
                        "length", MethodTypeDesc.of(CD_int));
                c.iload(0).with(InvokeDynamicInstruction.of(pool.invokeDynamicEntry(site)))
                        .with(InvokeInstruction.of(Opcode.INVOKEINTERFACE, length))
                        .i2d().invoke(Opcode.INVOKESTATIC, pool.methodRefEntry(owner, "twice",
                                MethodTypeDesc.of(CD_double, CD_double))).d2i().ireturn();
            });
            b.withMethodBody("absolute", unary, PUBLIC_STATIC, c -> {
                Label positive = c.newLabel();
                c.localVariable(0, "value", CD_int, c.startLabel(), c.endLabel());
                c.characterRange(c.startLabel(), positive, 1025, 2049, 1);
                c.characterRange(positive, c.endLabel(), 3073, 4097, 1);
                c.lineNumber(10).lineNumber(12).iload(0).lineNumber(12).ifge(positive);
                c.with(LineNumber.of(13)).iload(0).ineg().ireturn();
                c.labelBinding(positive).lineNumber(21).iload(0).ireturn();
            });
            var listClass = ClassDesc.of("java.util.List");
            b.withMethodBody("identity", MethodTypeDesc.of(listClass, listClass), PUBLIC_STATIC, c -> {
                c.localVariableType(0, "items", Signature.parseFrom("Ljava/util/List<Ljava/lang/String;>;"),
                        c.startLabel(), c.endLabel());
                c.localVariable(0, pool.utf8Entry("items"), pool.utf8Entry("Ljava/util/List;"),
                        c.startLabel(), c.endLabel());
                c.aload(0).areturn();
            });
            b.withMethodBody("sum", unary, PUBLIC_STATIC, c -> {
                int total = c.allocateLocal(TypeKind.INT);
                c.iconst_0().istore(total);
                Label loop = c.newBoundLabel();
                Label done = c.newLabel();
                c.iload(0).branch(Opcode.IFLE, done);
                c.iload(total).iload(0).iadd().istore(total).iinc(0, -1).goto_(loop);
                c.labelBinding(done).iload(total).ireturn();
            });
            b.withMethodBody("select", unary, PUBLIC_STATIC, c -> {
                Label zero = c.newLabel();
                Label join = c.newLabel();
                c.iload(0).with(BranchInstruction.of(Opcode.IFEQ, zero));
                c.iconst_1().goto_w(join);
                c.labelBinding(zero).iconst_m1().labelBinding(join).ireturn();
            });
            b.withMethodBody("selectLong", MethodTypeDesc.of(CD_long, CD_int), PUBLIC_STATIC, c -> {
                Label zero = c.newLabel();
                Label join = c.newLabel();
                c.iload(0).ifeq(zero).loadConstant(1L).goto_(join);
                c.labelBinding(zero).loadConstant(6000000000L).labelBinding(join).lreturn();
            });
            b.withMethodBody("countdown", unary, PUBLIC_STATIC, c -> {
                if (c.startLabel() != c.startLabel() || c.endLabel() != c.endLabel()) throw new AssertionError();
                c.iinc(0, -1).iload(0).ifgt(c.startLabel()).iload(0).ireturn();
            });
            b.withMethodBody("either", MethodTypeDesc.of(CD_int, CD_int, CD_int), PUBLIC_STATIC, c -> {
                Label take = c.newLabel();
                c.iload(0).iload(1).if_icmpeq(take).iload(0).iflt(take);
                for (int i = 0; i < 65; i++) c.nop();
                c.iconst_0().ireturn().labelBinding(take).iconst_1().ireturn();
            });
            b.withMethodBody("dense", unary, PUBLIC_STATIC, c -> {
                var negative = c.newLabel();
                var positive = c.newLabel();
                var fallback = c.newLabel();
                c.iload(0).tableswitch(fallback, List.of(SwitchCase.of(2, positive),
                        SwitchCase.of(-2, negative), SwitchCase.of(1, positive)));
                c.labelBinding(negative).iconst_m1().ireturn();
                c.labelBinding(positive).iconst_1().ireturn();
                c.labelBinding(fallback).iconst_0().ireturn();
            });
            b.withMethodBody("bounded", unary, PUBLIC_STATIC, c -> {
                var found = c.newLabel();
                var fallback = c.newLabel();
                c.nop().iload(0).with(TableSwitchInstruction.of(7, 10, fallback, List.of(SwitchCase.of(8, found))));
                c.labelBinding(fallback).iconst_0().ireturn();
                c.labelBinding(found).iconst_1().ireturn();
            });
            b.withMethodBody("sparse", unary, PUBLIC_STATIC, c -> {
                var a = c.newLabel();
                var z = c.newLabel();
                var fallback = c.newLabel();
                c.nop().nop().iload(0).lookupswitch(fallback, List.of(
                        SwitchCase.of(Integer.MAX_VALUE, z), SwitchCase.of(-1000, a),
                        SwitchCase.of(0, z), SwitchCase.of(Integer.MIN_VALUE, a)));
                c.labelBinding(fallback).iconst_0().ireturn();
                c.labelBinding(a).iconst_m1().ireturn();
                c.labelBinding(z).iconst_1().ireturn();
            });
            b.withMethodBody("emptySwitch", unary, PUBLIC_STATIC, c -> {
                var fallback = c.newLabel();
                c.nop().nop().nop().iload(0).with(LookupSwitchInstruction.of(fallback, List.of()));
                c.labelBinding(fallback).bipush(23).ireturn();
            });
            b.withMethodBody("repeat", unary, PUBLIC_STATIC, c -> {
                var done = c.newLabel();
                c.iinc(0, -1).iload(0).tableswitch(1, 2, done,
                        List.of(SwitchCase.of(1, c.startLabel()), SwitchCase.of(2, c.startLabel())));
                c.labelBinding(done).iload(0).ireturn();
            });
            b.withMethodBody("divide", MethodTypeDesc.of(CD_int, CD_int, CD_int), PUBLIC_STATIC, c -> {
                Label end = c.newLabel();
                Label handler = c.newLabel();
                c.exceptionCatch(c.startLabel(), end, handler, ClassDesc.of("java.lang.ArithmeticException"));
                c.iload(0).iload(1).idiv().labelBinding(end).ireturn();
                c.labelBinding(handler).pop().iconst_m1().ireturn();
            });
            b.withMethodBody("guard", MethodTypeDesc.ofDescriptor("([I)I"), PUBLIC_STATIC, c -> {
                c.aload(0).iconst_0().iaload();
                var end = c.newBoundLabel();
                c.ireturn();
                var handler = c.newBoundLabel();
                c.pop().bipush(-42).ireturn();
                c.exceptionCatchAll(c.startLabel(), end, handler);
            });
            b.withMethodBody("typed", unary, PUBLIC_STATIC, c -> {
                int temp = c.allocateLocal(TypeKind.LONG);
                c.loadLocal(TypeKind.INT, 0).conversion(TypeKind.INT, TypeKind.LONG)
                        .storeLocal(TypeKind.LONG, temp).loadLocal(TypeKind.LONG, temp)
                        .conversion(TypeKind.LONG, TypeKind.BYTE).return_(TypeKind.INT);
            });
            b.withMethodBody("lowBit", unary, PUBLIC_STATIC, c -> c.iload(0)
                    .conversion(TypeKind.INT, TypeKind.BOOLEAN).return_(TypeKind.BOOLEAN));
            b.withMethodBody("primitiveArray", unary, PUBLIC_STATIC, c -> c.iconst_1()
                    .newarray(TypeKind.SHORT).dup().iconst_0().iload(0).arrayStore(TypeKind.SHORT)
                    .iconst_0().arrayLoad(TypeKind.SHORT).return_(TypeKind.SHORT));
            b.withMethodBody("matrix", unary, PUBLIC_STATIC, c -> c.iconst_2().iload(0)
                    .multianewarray(ClassDesc.ofDescriptor("[[I"), 2).iconst_1().aaload().arraylength().ireturn());
            b.withMethodBody("allocations", unary, PUBLIC_STATIC, c -> {
                c.with(NewObjectInstruction.of(pool.classEntry(owner))).dup().lconst_0()
                        .invokespecial(owner, "<init>", ctor).pop();
                c.iload(0).with(NewReferenceArrayInstruction.of(pool.classEntry(CD_String))).arraylength();
                c.iconst_3().with(NewPrimitiveArrayInstruction.of(TypeKind.DOUBLE)).arraylength().iadd();
                c.iconst_2().iload(0).with(NewMultiArrayInstruction.of(
                        pool.classEntry(ClassDesc.ofDescriptor("[[I")), 2)).arraylength().iadd().ireturn();
            });
            for (int i = 0; i < 256; i++) pool.intEntry(i);
            b.withMethodBody("largePool", MethodTypeDesc.of(CD_String), PUBLIC_STATIC,
                    c -> c.loadConstant("wide index").areturn());
            b.withMethodBody("unused", MethodTypeDesc.ofDescriptor("()V"), PUBLIC_STATIC, c -> {
                try {
                    c.newarray(TypeKind.REFERENCE);
                    throw new AssertionError();
                } catch (IllegalArgumentException expected) {}
                try {
                    c.conversion(TypeKind.REFERENCE, TypeKind.INT);
                    throw new AssertionError();
                } catch (IllegalArgumentException expected) {}
                for (int dims = 0; dims <= 256; dims += 256) {
                    try {
                        NewMultiArrayInstruction.of(pool.classEntry(ClassDesc.ofDescriptor("[[I")), dims);
                        throw new AssertionError();
                    } catch (IllegalArgumentException expected) {}
                }
                try {
                    c.receiverSlot();
                    throw new AssertionError();
                } catch (IllegalStateException expected) {
                    c.nop().return_(TypeKind.VOID);
                }
            });
        });
        System.out.println(Arrays.toString(result));
        for (var m : cf.parse(result).methods()) {
            var code = m.findAttribute(Attributes.code()).orElseThrow();
            System.out.println(m.methodName().stringValue() + " " + code.maxStack() + " " + code.maxLocals()
                    + " " + Arrays.toString(code.codeArray()));
        }
        debugOptions(ClassFile.of(DebugElementsOption.DROP_DEBUG));
        debugOptions(ClassFile.of(LineNumbersOption.DROP_LINE_NUMBERS));
        debugOptions(ClassFile.of(DebugElementsOption.DROP_DEBUG, LineNumbersOption.DROP_LINE_NUMBERS));
    }
}
