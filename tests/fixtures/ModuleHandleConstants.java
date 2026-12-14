// Generate ldc instructions that javac does not expose in Java source.
import java.lang.classfile.ClassFile;
import java.lang.constant.ClassDesc;
import java.lang.constant.DirectMethodHandleDesc.Kind;
import java.lang.constant.DynamicConstantDesc;
import java.lang.constant.MethodHandleDesc;
import java.lang.constant.MethodTypeDesc;
import java.nio.file.Files;
import java.nio.file.Path;
import static java.lang.constant.ConstantDescs.*;

public class ModuleHandleConstants {
    public static void main(String[] args) throws Exception {
        var item = ClassDesc.of("internal.Item");
        var sum = MethodHandleDesc.ofMethod(Kind.STATIC, item, "sum", MethodTypeDesc.of(CD_int, CD_int, CD_int));
        var field = MethodHandleDesc.ofField(Kind.STATIC_GETTER, item, "shared", CD_int);
        var hidden = ClassDesc.of("hidden.Secret");
        var mixed = MethodTypeDesc.of(hidden, item.arrayType());
        var bootstrap = MethodHandleDesc.ofMethod(Kind.STATIC, ClassDesc.of("main.ModuleLinkageProbe"),
                "bootstrap", MethodTypeDesc.of(CD_String, CD_MethodHandles_Lookup, CD_String, CD_Class,
                        CD_MethodType, CD_Class));
        var dynamic = DynamicConstantDesc.ofNamed(bootstrap, "mixed", CD_String, mixed, item);
        var make = MethodHandleDesc.ofMethod(Kind.STATIC, hidden, "make",
                MethodTypeDesc.of(CD_Object, CD_MethodHandles_Lookup, CD_String, CD_Class));
        var made = DynamicConstantDesc.ofNamed(make, "created", item);
        for (String name : new String[]{"EarlyHandle", "LaterHandle", "SignatureOnly"}) {
            byte[] bytes = ClassFile.of().build(ClassDesc.of("main." + name), builder -> {
                builder.withVersion(55, 0);
                builder.withMethodBody("sum", MethodTypeDesc.of(CD_MethodHandle), ClassFile.ACC_STATIC,
                        code -> code.ldc(sum).areturn());
                builder.withMethodBody("field", MethodTypeDesc.of(CD_MethodHandle), ClassFile.ACC_STATIC,
                        code -> code.ldc(field).areturn());
                builder.withMethodBody("signature", MethodTypeDesc.of(CD_MethodType), ClassFile.ACC_STATIC,
                        code -> code.ldc(MethodTypeDesc.of(item, item.arrayType())).areturn());
                builder.withMethodBody("mixed", MethodTypeDesc.of(CD_MethodType), ClassFile.ACC_STATIC,
                        code -> code.ldc(mixed).areturn());
                builder.withMethodBody("dynamic", MethodTypeDesc.of(CD_String), ClassFile.ACC_STATIC,
                        code -> code.ldc(dynamic).areturn());
                builder.withMethodBody("made", MethodTypeDesc.of(CD_Object), ClassFile.ACC_STATIC,
                        code -> code.ldc(made).areturn());
                builder.withMethodBody("type", MethodTypeDesc.of(CD_Class), ClassFile.ACC_STATIC,
                        code -> code.ldc(item).areturn());
            });
            Files.write(Path.of(args[0], name + ".class"), bytes);
        }
    }
}
