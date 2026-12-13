import java.lang.classfile.ClassFile;
import java.lang.constant.*;
import java.nio.file.*;
import static java.lang.constant.ConstantDescs.*;
import static java.lang.constant.DirectMethodHandleDesc.Kind.STATIC;

public class WriteLinkageSites {
    public static void main(String[] args) throws Exception {
        var resolver = MethodHandleDesc.ofMethod(STATIC, ClassDesc.of("BootstrapLinkageProbe"), "argument",
                MethodTypeDesc.of(CD_Object, CD_MethodHandles_Lookup, CD_String, CD_Class));
        var input = DynamicConstantDesc.ofNamed(resolver, "input", CD_Object);
        var absent = MethodHandleDesc.ofMethod(STATIC, CD_ConstantBootstraps, "absent",
                BSM_EXPLICIT_CAST.invocationType());
        var wrong = MethodHandleDesc.ofMethod(STATIC, CD_ConstantBootstraps, "nullConstant",
                BSM_EXPLICIT_CAST.invocationType());
        var missing = DynamicConstantDesc.ofNamed(absent, "missing", CD_Object, input);
        var sites = new DynamicConstantDesc<?>[]{
            missing,
            DynamicConstantDesc.ofNamed(wrong, "descriptor", CD_Object, input),
            DynamicConstantDesc.ofNamed(BSM_NULL_CONSTANT, "extra", CD_Object, input),
            DynamicConstantDesc.ofNamed(BSM_GET_STATIC_FINAL, "tooFew", CD_Object),
            DynamicConstantDesc.ofNamed(BSM_INVOKE, "noHandle", CD_Object),
            DynamicConstantDesc.ofNamed(BSM_EXPLICIT_CAST, "cast", CD_Object, input),
            DynamicConstantDesc.ofNamed(BSM_NULL_CONSTANT, "many", CD_Object, 1, 2, 3, 4, 5, 6, 7),
            DynamicConstantDesc.ofNamed(BSM_NULL_CONSTANT, "literal", CD_Object, "extra"),
            DynamicConstantDesc.ofNamed(BSM_NULL_CONSTANT, "nested", CD_Object, missing)
        };
        byte[] bytes = ClassFile.of().build(ClassDesc.of("LinkageSites"), builder -> {
            builder.withVersion(55, 0);
            for (var site : sites) {
                builder.withMethodBody(site.constantName(), MethodTypeDesc.of(CD_Object), ClassFile.ACC_STATIC,
                        code -> code.ldc(site).areturn());
            }
        });
        Files.write(Path.of(args[0], "LinkageSites.class"), bytes);
    }
}
