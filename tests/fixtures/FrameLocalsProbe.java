import java.lang.classfile.ClassFile;
import java.lang.constant.ClassDesc;
import java.lang.constant.MethodTypeDesc;
import java.nio.file.Files;
import java.nio.file.Path;

import static java.lang.classfile.ClassFile.*;
import static java.lang.constant.ConstantDescs.CD_int;
import static java.lang.constant.ConstantDescs.CD_Object;
import static java.lang.constant.ConstantDescs.CD_void;

public class FrameLocalsProbe {
    public static void main(String[] args) throws Exception {
        var unary = MethodTypeDesc.of(CD_int, CD_int);
        int flags = ACC_PUBLIC | ACC_STATIC;
        byte[] data = ClassFile.of().build(ClassDesc.of("FrameLocals"), b -> {
            b.withMethodBody("<init>", MethodTypeDesc.of(CD_void), ACC_PUBLIC, c ->
                c.aload(0).invokespecial(CD_Object, "<init>", MethodTypeDesc.of(CD_void)).return_());
            b.withMethodBody("instance", MethodTypeDesc.ofDescriptor("([II)I"), ACC_PUBLIC, c -> {
                var other = c.newLabel();
                c.iconst_3().istore(6).iload(2).ifeq(other).iload(2).ireturn()
                 .labelBinding(other).iload(6).ireturn();
            });
            b.withMethodBody("copy", MethodTypeDesc.ofDescriptor("(JLjava/lang/String;I)Ljava/lang/String;"), flags, c -> {
                var done = c.newLabel();
                c.aload(2).astore(4).aload(4).astore(5).iload(3).ifeq(done)
                 .aconst_null().astore(5).labelBinding(done).aload(5).areturn();
            });
            b.withMethodBody("array", MethodTypeDesc.ofDescriptor("([I)[I"), flags, c -> {
                var done = c.newLabel();
                c.aload(0).astore(1).aload(1).goto_(done).labelBinding(done).areturn();
            });
            b.withMethodBody("self", MethodTypeDesc.ofDescriptor("()LFrameLocals;"), ACC_PUBLIC, c -> {
                var done = c.newLabel();
                c.aload(0).goto_(done).labelBinding(done).areturn();
            });
            b.withMethodBody("empty", MethodTypeDesc.ofDescriptor("()Ljava/lang/Object;"), flags, c -> {
                var done = c.newLabel();
                c.aconst_null().astore(0).goto_(done).labelBinding(done).aload(0).areturn();
            });
            b.withMethodBody("same", MethodTypeDesc.ofDescriptor("(Ljava/lang/String;Ljava/lang/String;I)Ljava/lang/String;"), flags, c -> {
                var done = c.newLabel();
                c.aload(0).astore(3).iload(2).ifeq(done).aload(1).astore(3)
                 .labelBinding(done).aload(3).areturn();
            });
            b.withMethodBody("number", MethodTypeDesc.ofDescriptor("(Ljava/lang/Integer;Ljava/lang/Double;I)Ljava/lang/Number;"), flags, c -> {
                var done = c.newLabel();
                c.aload(0).astore(3).iload(2).ifeq(done).aload(1).astore(3)
                 .labelBinding(done).aload(3).areturn();
            });
            b.withMethodBody("custom", MethodTypeDesc.ofDescriptor("(LFrameLeft;LFrameRight;I)LFrameParent;"), flags, c -> {
                var done = c.newLabel();
                c.aload(0).astore(3).iload(2).ifeq(done).aload(1).astore(3)
                 .labelBinding(done).aload(3).areturn();
            });
            b.withMethodBody("arrays", MethodTypeDesc.ofDescriptor("([Ljava/lang/String;[Ljava/lang/Integer;I)[Ljava/lang/Object;"), flags, c -> {
                var other = c.newLabel();
                var done = c.newLabel();
                c.iload(2).ifeq(other).aload(0).goto_(done)
                 .labelBinding(other).aload(1).labelBinding(done).areturn();
            });
            b.withMethodBody("nullable", MethodTypeDesc.ofDescriptor("(Ljava/lang/String;I)Ljava/lang/String;"), flags, c -> {
                var other = c.newLabel();
                var done = c.newLabel();
                c.iload(1).ifeq(other).aconst_null().goto_(done)
                 .labelBinding(other).aload(0).labelBinding(done).areturn();
            });
            b.withMethodBody("mixed", unary, flags, c -> {
                var other = c.newLabel();
                c.iconst_3().istore(1).lconst_1().lstore(2).dconst_1().dstore(4)
                 .iload(0).ifeq(other).iload(1).ireturn()
                 .labelBinding(other).lload(2).l2i().dload(4).d2i().iadd().ireturn();
            });
            b.withMethodBody("full", MethodTypeDesc.ofDescriptor("(Ljava/lang/String;JDFI)I"), flags, c -> {
                var other = c.newLabel();
                c.iconst_1().istore(7).iconst_2().istore(8).fconst_1().fstore(9).iconst_4().istore(10)
                 .iload(6).ifeq(other).iload(10).ireturn()
                 .labelBinding(other).iload(7).iload(8).iadd().ireturn();
            });
            b.withMethodBody("sparse", unary, flags, c -> {
                var other = c.newLabel();
                c.iconst_5().istore(5).iload(0).ifeq(other).iload(0).ireturn()
                 .labelBinding(other).iload(5).ireturn();
            });
            b.withMethodBody("chop", unary, flags, c -> {
                var skip = c.newLabel();
                var inner = c.newLabel();
                c.iload(0).ifeq(skip).iconst_2().istore(1).lconst_1().lstore(2)
                 .iload(0).iflt(inner).iconst_1().ireturn()
                 .labelBinding(inner).iload(1).ireturn()
                 .labelBinding(skip).iconst_0().ireturn();
            });
            b.withMethodBody("join", unary, flags, c -> {
                var done = c.newLabel();
                c.iload(0).ifeq(done).iconst_1().istore(1).labelBinding(done).iload(0).ireturn();
            });
            b.withMethodBody("stack", unary, flags, c -> {
                var target = c.newLabel();
                c.iconst_1().istore(1).iload(1).goto_(target).labelBinding(target).ireturn();
            });
            b.withMethodBody("overlap", unary, flags, c -> {
                var target = c.newLabel();
                c.lconst_1().lstore(1).iconst_4().istore(2).iload(0).ifeq(target).iload(0).ireturn()
                 .labelBinding(target).iload(2).ireturn();
            });
            b.withMethodBody("conflict", unary, flags, c -> {
                var target = c.newLabel();
                c.lconst_1().lstore(1).iconst_5().istore(3).iload(0).ifeq(target)
                 .dconst_1().dstore(1).labelBinding(target).iload(3).ireturn();
            });
        });
        if (FrameState.initialized) throw new AssertionError("Hierarchy lookup initialized FrameParent");
        Files.write(Path.of(args[0]).resolve("FrameLocals.class"), data);
    }
}

class FrameState { static boolean initialized; }
class FrameParent {
    static { FrameState.initialized = true; }
}
class FrameLeft extends FrameParent {}
class FrameRight extends FrameParent {}
