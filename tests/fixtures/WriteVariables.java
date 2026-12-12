import java.lang.classfile.ClassBuilder;
import java.lang.classfile.ClassFile;
import java.lang.constant.ClassDesc;
import java.lang.constant.DynamicConstantDesc;
import java.lang.constant.MethodTypeDesc;
import java.nio.file.Files;
import java.nio.file.Path;
import static java.lang.constant.ConstantDescs.*;

class WriteVariables {
    static final ClassDesc BASE = ClassDesc.of("DynamicVarHandleProbe$Base");
    static final ClassDesc CHILD = ClassDesc.of("DynamicVarHandleProbe$Child");

    static void load(ClassBuilder builder, String method, boolean isStatic,
                     ClassDesc owner, String field, ClassDesc type, ClassDesc result) {
        var constant = DynamicConstantDesc.ofNamed(
                isStatic ? BSM_VARHANDLE_STATIC_FIELD : BSM_VARHANDLE_FIELD,
                field, result, owner, type);
        builder.withMethodBody(method, MethodTypeDesc.of(result), ClassFile.ACC_STATIC,
                code -> code.ldc(constant).areturn());
    }

    public static void main(String[] args) throws Exception {
        byte[] bytes = ClassFile.of().build(ClassDesc.of("Variables"), builder -> {
            builder.withVersion(55, 0);
            load(builder, "count", false, CHILD, "count", CD_int, CD_VarHandle);
            load(builder, "label", true, CHILD, "label", CD_String, CD_VarHandle);
            load(builder, "missing", false, BASE, "absent", CD_int, CD_VarHandle);
            load(builder, "hidden", false, BASE, "hidden", CD_int, CD_VarHandle);
            load(builder, "mismatch", true, BASE, "count", CD_int, CD_VarHandle);
            load(builder, "wrongType", false, BASE, "count", CD_long, CD_VarHandle);
            load(builder, "wrongResult", false, BASE, "count", CD_int, CD_Object);
        });
        Files.write(Path.of(args[0], "Variables.class"), bytes);
    }
}
