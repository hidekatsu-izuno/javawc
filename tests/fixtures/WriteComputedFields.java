import java.lang.classfile.ClassFile;
import java.lang.constant.*;
import java.nio.file.*;
import static java.lang.constant.ConstantDescs.*;

public class WriteComputedFields {
    public static void main(String[] args) throws Exception {
        var resolver = MethodHandleDesc.ofMethod(DirectMethodHandleDesc.Kind.STATIC,
                ClassDesc.of("ComputedFieldProbe"), "owner",
                MethodTypeDesc.of(CD_Object, CD_MethodHandles_Lookup, CD_String, CD_Class));
        byte[] bytes = ClassFile.of().build(ClassDesc.of("ComputedFields"), builder -> {
            builder.withVersion(55, 0);
            for (String name : new String[]{"mutable", "instance", "hidden", "missing", "wrongType",
                    "badOwner", "missingOwner", "number", "ratio", "text"}) {
                var type = switch (name) {
                    case "number" -> CD_long;
                    case "ratio" -> CD_double;
                    case "text" -> CD_String;
                    default -> CD_int;
                };
                var owner = DynamicConstantDesc.ofNamed(resolver, name.endsWith("Owner") ? name : "owner", CD_Object);
                String field = name.equals("wrongType") ? "number" : name;
                var value = DynamicConstantDesc.ofNamed(BSM_GET_STATIC_FINAL, field, type, owner);
                builder.withMethodBody(name, MethodTypeDesc.of(type), ClassFile.ACC_STATIC, code -> {
                    code.ldc(value);
                    if (type == CD_long) code.lreturn();
                    else if (type == CD_double) code.dreturn();
                    else if (type == CD_int) code.ireturn();
                    else code.areturn();
                });
            }
        });
        Files.write(Path.of(args[0], "ComputedFields.class"), bytes);
    }
}
