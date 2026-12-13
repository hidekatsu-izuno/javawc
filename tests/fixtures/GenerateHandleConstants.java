import java.lang.classfile.ClassBuilder;
import java.lang.classfile.ClassFile;
import java.lang.constant.ClassDesc;
import java.lang.constant.MethodHandleDesc;
import java.lang.constant.MethodTypeDesc;
import java.nio.file.Files;
import java.nio.file.Path;

import static java.lang.constant.ConstantDescs.*;
import static java.lang.constant.DirectMethodHandleDesc.Kind.*;

// javac emits method handles as bootstrap arguments. Use the classfile API
// to exercise direct ldc instructions in an ordinary Java 8 class file.
public class GenerateHandleConstants {
    static void add(ClassBuilder builder, String name, MethodHandleDesc value) {
        builder.withMethodBody(name, MethodTypeDesc.of(CD_MethodHandle),
                ClassFile.ACC_PUBLIC | ClassFile.ACC_STATIC, code -> code.ldc(value).areturn());
    }

    public static void main(String[] args) throws Exception {
        if (args.length == 2 && args[1].equals("initialization")) {
            String prefix = "HandleInitializationTraceProbe$";
            byte[] bytes = ClassFile.of().build(ClassDesc.of("HandleConstants"), builder -> {
                builder.withVersion(52, 0).withFlags(ClassFile.ACC_PUBLIC | ClassFile.ACC_SUPER);
                add(builder, "read", MethodHandleDesc.ofField(STATIC_GETTER,
                        ClassDesc.of(prefix + "ConstantRead"), "n", CD_int));
                add(builder, "write", MethodHandleDesc.ofField(STATIC_SETTER,
                        ClassDesc.of(prefix + "ConstantWrite"), "n", CD_int));
                add(builder, "call", MethodHandleDesc.ofMethod(STATIC,
                        ClassDesc.of(prefix + "ConstantAction"), "call", MethodTypeDesc.of(CD_void)));
                add(builder, "create", MethodHandleDesc.ofConstructor(ClassDesc.of(prefix + "ConstantConstruct")));
            });
            Files.write(Path.of(args[0], "HandleConstants.class"), bytes);
            return;
        }
        var target = ClassDesc.of("HandleConstantProbe$Target");
        var face = ClassDesc.of("HandleConstantProbe$Reader");
        var reader = MethodTypeDesc.of(CD_int);
        byte[] bytes = ClassFile.of().build(ClassDesc.of("HandleConstants"), builder -> {
            builder.withVersion(52, 0).withFlags(ClassFile.ACC_PUBLIC | ClassFile.ACC_SUPER);
            var sum = MethodHandleDesc.ofMethod(STATIC, target, "sum",
                    MethodTypeDesc.of(CD_int, CD_int.arrayType()));
            add(builder, "sum", sum);
            add(builder, "same", sum);
            // Force the remaining constants beyond the one-byte ldc index.
            for (int i = 0; i < 256; i++) builder.constantPool().utf8Entry("pad" + i);
            add(builder, "get", MethodHandleDesc.ofField(GETTER, target, "value", CD_int));
            add(builder, "set", MethodHandleDesc.ofField(SETTER, target, "value", CD_int));
            add(builder, "readShared", MethodHandleDesc.ofField(STATIC_GETTER, target, "shared", CD_long));
            add(builder, "writeShared", MethodHandleDesc.ofField(STATIC_SETTER, target, "shared", CD_long));
            add(builder, "missingField", MethodHandleDesc.ofField(GETTER, target, "absent", CD_int));
            add(builder, "finalField", MethodHandleDesc.ofField(SETTER, target, "fixed", CD_int));
            add(builder, "missingMethod", MethodHandleDesc.ofMethod(VIRTUAL, target, "absent", reader));
            add(builder, "hidden", MethodHandleDesc.ofMethod(STATIC, target, "hidden", reader));
            add(builder, "create", MethodHandleDesc.ofConstructor(target, CD_int));
            add(builder, "read", MethodHandleDesc.ofMethod(VIRTUAL, target, "read", reader));
            add(builder, "viaInterface", MethodHandleDesc.ofMethod(INTERFACE_VIRTUAL, face, "read", reader));
        });
        Files.write(Path.of(args[0], "HandleConstants.class"), bytes);

        var defaults = ClassDesc.of("HandleConstantProbe$Defaults");
        var child = ClassDesc.of("SpecialConstants");
        byte[] special = ClassFile.of().build(child, builder -> {
            builder.withVersion(52, 0).withFlags(ClassFile.ACC_PUBLIC | ClassFile.ACC_SUPER)
                    .withSuperclass(target).withInterfaceSymbols(defaults);
            builder.withMethodBody("<init>", MethodTypeDesc.of(CD_void), ClassFile.ACC_PUBLIC,
                    code -> code.aload(0).bipush(19).invokespecial(target, "<init>",
                            MethodTypeDesc.of(CD_void, CD_int)).return_());
            builder.withMethodBody("read", reader, ClassFile.ACC_PUBLIC,
                    code -> code.bipush(99).ireturn());
            builder.withMethodBody("score", reader, ClassFile.ACC_PUBLIC,
                    code -> code.bipush(77).ireturn());
            add(builder, "superRead", MethodHandleDesc.ofMethod(SPECIAL, target, "read", reader));
            add(builder, "defaultScore", MethodHandleDesc.ofMethod(INTERFACE_SPECIAL, defaults,
                    "score", reader));
            add(builder, "superAdd", MethodHandleDesc.ofMethod(SPECIAL, target, "add",
                    MethodTypeDesc.of(CD_void, CD_long, CD_int.arrayType())));
        });
        Files.write(Path.of(args[0], "SpecialConstants.class"), special);
    }
}
