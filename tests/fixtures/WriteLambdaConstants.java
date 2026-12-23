import java.lang.classfile.ClassFile;
import java.lang.constant.*;
import java.nio.file.*;
import static java.lang.constant.ConstantDescs.*;
import static java.lang.constant.DirectMethodHandleDesc.Kind.STATIC;

public class WriteLambdaConstants {
    public static void main(String[] args) throws Exception {
        var owner = ClassDesc.of("LambdaConstantsProbe");
        var meta = ClassDesc.of("java.lang.invoke.LambdaMetafactory");
        var bootstrap = MethodHandleDesc.ofMethod(STATIC, meta, "metafactory", MethodTypeDesc.of(
                CD_CallSite, CD_MethodHandles_Lookup, CD_String, CD_MethodType,
                CD_MethodType, CD_MethodHandle, CD_MethodType));
        var alt = MethodHandleDesc.ofMethod(STATIC, meta, "altMetafactory", MethodTypeDesc.of(
                CD_CallSite, CD_MethodHandles_Lookup, CD_String, CD_MethodType, CD_Object.arrayType()));
        var resolve = MethodHandleDesc.ofMethod(STATIC, owner, "resolve", MethodTypeDesc.of(
                CD_Object, CD_MethodHandles_Lookup, CD_String, CD_Class, CD_Object));
        var action = ClassDesc.of("LambdaConstantsProbe$Action");
        var factory = MethodTypeDesc.of(action, CD_int);
        var unary = MethodTypeDesc.of(CD_int, CD_int);
        var plus = MethodHandleDesc.ofMethod(STATIC, owner, "plus",
                MethodTypeDesc.of(CD_int, CD_int, CD_int));
        var sam = DynamicConstantDesc.ofNamed(resolve, "sam", CD_MethodType, unary);
        var impl = DynamicConstantDesc.ofNamed(resolve, "impl", CD_MethodHandle, plus);
        var dynamic = DynamicConstantDesc.ofNamed(resolve, "dynamic", CD_MethodType, unary);
        var flags = DynamicConstantDesc.ofNamed(resolve, "flags", CD_int, 3);
        var marker = DynamicConstantDesc.ofNamed(resolve, "marker", CD_Class,
                ClassDesc.of("LambdaConstantsProbe$Marker"));
        var negative = DynamicConstantDesc.ofNamed(resolve, "negative", CD_int, -1);
        var broken = DynamicConstantDesc.ofNamed(resolve, "broken", CD_MethodHandle, plus);
        var skipped = DynamicConstantDesc.ofNamed(resolve, "skipped", CD_MethodType, unary);
        var sites = new DynamicCallSiteDesc[] {
            DynamicCallSiteDesc.of(bootstrap, "apply", factory, sam, impl, dynamic),
            DynamicCallSiteDesc.of(alt, "apply", factory, sam, impl, dynamic, flags, 1, marker),
            DynamicCallSiteDesc.of(bootstrap, "apply", factory, sam, broken, skipped),
            DynamicCallSiteDesc.of(alt, "apply", factory, sam, broken, skipped, 0),
            DynamicCallSiteDesc.of(alt, "apply", factory, sam, impl, dynamic, 2, negative),
            DynamicCallSiteDesc.of(alt, "apply", factory, sam, impl, dynamic, 4, negative)
        };
        var bytes = ClassFile.of().build(ClassDesc.of("LambdaConstants"), builder -> {
            builder.withVersion(55, 0);
            for (int i = 0; i < sites.length; i++) {
                var site = sites[i];
                builder.withMethodBody("make" + i, factory, ClassFile.ACC_STATIC,
                        code -> code.iload(0).invokedynamic(site).areturn());
            }
        });
        Files.write(Path.of(args[0], "LambdaConstants.class"), bytes);
    }
}
