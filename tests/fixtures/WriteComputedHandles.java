import java.lang.classfile.ClassFile;
import java.lang.constant.*;
import java.nio.file.*;
import static java.lang.constant.ConstantDescs.*;

public class WriteComputedHandles {
    public static void main(String[] args) throws Exception {
        var resolver = MethodHandleDesc.ofMethod(DirectMethodHandleDesc.Kind.STATIC,
                ClassDesc.of("ComputedHandleProbe"), "resolve",
                MethodTypeDesc.of(CD_Object, CD_MethodHandles_Lookup, CD_String, CD_Class));
        var sum = DynamicConstantDesc.ofNamed(resolver, "sum", CD_MethodHandle);
        var wide = DynamicConstantDesc.ofNamed(BSM_INVOKE, "wide", CD_long, sum, 4, 8, 16);
        var empty = DynamicConstantDesc.ofNamed(BSM_INVOKE, "empty", CD_int, sum);
        var incompatible = DynamicConstantDesc.ofNamed(BSM_INVOKE, "incompatible", CD_String, sum, 12);
        var negative = DynamicConstantDesc.ofNamed(BSM_INVOKE, "negative", CD_int, sum, -1);
        byte[] bytes = ClassFile.of().build(ClassDesc.of("ComputedHandles"), builder -> {
            builder.withVersion(55, 0);
            builder.withMethodBody("wide", MethodTypeDesc.of(CD_long), ClassFile.ACC_STATIC,
                    code -> code.ldc(wide).lreturn());
            builder.withMethodBody("empty", MethodTypeDesc.of(CD_int), ClassFile.ACC_STATIC,
                    code -> code.ldc(empty).ireturn());
            builder.withMethodBody("incompatible", MethodTypeDesc.of(CD_String), ClassFile.ACC_STATIC,
                    code -> code.ldc(incompatible).areturn());
            builder.withMethodBody("negative", MethodTypeDesc.of(CD_int), ClassFile.ACC_STATIC,
                    code -> code.ldc(negative).ireturn());
            for (String name : new String[]{"text", "bad", "missing"}) {
                var handle = DynamicConstantDesc.ofNamed(resolver, name, CD_Object);
                var value = DynamicConstantDesc.ofNamed(BSM_INVOKE, name, CD_String, handle, "ok");
                builder.withMethodBody(name, MethodTypeDesc.of(CD_String), ClassFile.ACC_STATIC,
                        code -> code.ldc(value).areturn());
            }
        });
        Files.write(Path.of(args[0], "ComputedHandles.class"), bytes);
    }
}
