import java.lang.classfile.ClassFile;
import java.lang.constant.*;
import java.nio.file.*;

import static java.lang.constant.ConstantDescs.*;
import static java.lang.constant.DirectMethodHandleDesc.Kind.*;

// A classfile can name these handles as bootstraps even though javac does
// not generate them. The VM resolves the handle before adapting the call.
public class WriteBootstrapHandles {
    public static void main(String[] args) throws Exception {
        boolean constant = args[1].equals("constant");
        var target = ClassDesc.of("HandleTarget");
        var type = MethodTypeDesc.of(CD_int);
        var sideEffect = MethodHandleDesc.ofMethod(STATIC, ClassDesc.of("BootstrapHandleProbe"),
                "argument", MethodTypeDesc.of(CD_int, CD_MethodHandles_Lookup, CD_String, CD_Class));
        var handles = new DirectMethodHandleDesc[] {
            MethodHandleDesc.ofField(GETTER, target, "value", CD_int),
            MethodHandleDesc.ofField(STATIC_GETTER, target, "shared", CD_int),
            MethodHandleDesc.ofField(SETTER, target, "value", CD_int),
            MethodHandleDesc.ofField(STATIC_SETTER, target, "shared", CD_int),
            MethodHandleDesc.ofMethod(VIRTUAL, target, "read", type),
            MethodHandleDesc.ofMethod(SPECIAL, target, "read", type),
            MethodHandleDesc.ofMethod(INTERFACE_VIRTUAL, ClassDesc.of("Action"), "run", type),
            MethodHandleDesc.ofMethod(STATIC, target, "bad", MethodTypeDesc.of(CD_int, CD_Object)),
        };
        byte[] bytes = ClassFile.of().build(ClassDesc.of("BootstrapHandles"), builder -> {
            builder.withVersion(constant ? 55 : 52, 0).withSuperclass(target);
            var probe = ClassDesc.of("BootstrapHandleProbe");
            builder.withMethodBody("control", type, ClassFile.ACC_STATIC, code -> {
                if (constant) {
                    var good = MethodHandleDesc.ofMethod(STATIC, probe, "constant",
                            MethodTypeDesc.of(CD_int, CD_MethodHandles_Lookup, CD_String, CD_Class, CD_int));
                    var arg = DynamicConstantDesc.ofNamed(sideEffect, "control", CD_int);
                    code.ldc(DynamicConstantDesc.ofNamed(good, "control", CD_int, arg)).ireturn();
                } else {
                    var good = MethodHandleDesc.ofMethod(STATIC, probe, "site",
                            MethodTypeDesc.of(CD_CallSite, CD_MethodHandles_Lookup, CD_String, CD_MethodType));
                    code.invokedynamic(DynamicCallSiteDesc.of(good, "control", type)).ireturn();
                }
            });
            for (var handle : handles) {
                String name = handle.kind().name();
                builder.withMethodBody(name, type, ClassFile.ACC_STATIC, code -> {
                    if (constant) {
                        var arg = DynamicConstantDesc.ofNamed(sideEffect, name, CD_int);
                        code.ldc(DynamicConstantDesc.ofNamed(handle, name, CD_int, arg)).ireturn();
                    } else {
                        code.invokedynamic(DynamicCallSiteDesc.of(handle, name, type)).ireturn();
                    }
                });
            }
        });
        Files.write(Path.of(args[0], "BootstrapHandles.class"), bytes);
    }
}
