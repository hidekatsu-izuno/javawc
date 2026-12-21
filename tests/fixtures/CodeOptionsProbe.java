import java.lang.classfile.*;
import java.lang.constant.*;
import java.util.Arrays;

import static java.lang.classfile.ClassFile.*;
import static java.lang.classfile.ClassFile.DeadLabelsOption.*;
import static java.lang.classfile.ClassFile.StackMapsOption.*;
import static java.lang.constant.ConstantDescs.*;

public class CodeOptionsProbe {
    static final int FLAGS = ACC_PUBLIC | ACC_STATIC;

    static void labels(ClassFile cf, int mode) {
        try {
            byte[] bytes = cf.build(ClassDesc.of("Ranges"), b ->
                    b.withMethodBody("read", MethodTypeDesc.of(CD_int, CD_int), FLAGS, c -> {
                        Label missing = c.newLabel();
                        Label end = c.newLabel();
                        Label handler = c.newLabel();
                        if (mode == 0) {
                            c.localVariable(0, "lost", CD_int, c.startLabel(), missing);
                            c.localVariable(0, "kept", CD_int, c.startLabel(), end);
                            c.localVariableType(0, "gone", Signature.parseFrom("Ljava/util/List<Ljava/lang/String;>;"),
                                    missing, c.endLabel());
                            c.characterRange(missing, end, 1025, 1027, 1);
                            c.characterRange(c.startLabel(), end, 2049, 2051, 1);
                        }
                        if (mode == 1 || mode == 2)
                            c.exceptionCatchAll(c.startLabel(), end, missing);
                        if (mode == 2 || mode == 4)
                            c.exceptionCatchAll(c.startLabel(), end, handler);
                        if (mode == 3)
                            c.iload(0).ifeq(missing);
                        c.iconst_1().iload(0).idiv().labelBinding(end).ireturn();
                        if (mode == 2 || mode == 4)
                            c.labelBinding(handler).pop().iconst_m1().ireturn();
                    }));
            System.out.println("labels " + mode + " " + Arrays.toString(bytes));
        } catch (IllegalArgumentException e) {
            System.out.println("rejected " + mode);
        }
    }

    static void frames(ClassFile cf, int version) {
        byte[] bytes = cf.build(ClassDesc.of("Frames"), b -> {
            b.withVersion(version, 0);
            b.withMethodBody("abs", MethodTypeDesc.of(CD_int, CD_int), FLAGS, c -> {
                Label positive = c.newLabel();
                c.iload(0).ifge(positive).iload(0).ineg().ireturn();
                c.labelBinding(positive).iload(0).ireturn();
            });
        });
        System.out.println("frames " + version + " " + Arrays.toString(bytes));
    }

    public static void main(String[] args) {
        ClassFile drop = ClassFile.of(DROP_DEAD_LABELS);
        for (int mode = 0; mode < 4; mode++) {
            labels(ClassFile.of(), mode);
            labels(drop, mode);
        }
        labels(drop.withOptions(FAIL_ON_DEAD_LABELS), 0);
        labels(drop, 4); // Control with just the surviving handler.
        for (int version : new int[]{49, 50, 69}) {
            frames(ClassFile.of(), version);
            frames(ClassFile.of(GENERATE_STACK_MAPS), version);
            frames(ClassFile.of(DROP_STACK_MAPS), version);
        }
    }
}
