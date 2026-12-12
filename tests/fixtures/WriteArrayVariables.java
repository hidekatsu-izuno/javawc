import java.lang.classfile.ClassBuilder;
import java.lang.classfile.ClassFile;
import java.lang.constant.ClassDesc;
import java.lang.constant.DynamicConstantDesc;
import java.lang.constant.MethodTypeDesc;
import java.nio.file.Files;
import java.nio.file.Path;
import static java.lang.constant.ConstantDescs.*;

class WriteArrayVariables {
    static void load(ClassBuilder builder, String name, ClassDesc type, ClassDesc result) {
        var constant = DynamicConstantDesc.ofNamed(BSM_VARHANDLE_ARRAY, name, result, type);
        builder.withMethodBody(name, MethodTypeDesc.of(result), ClassFile.ACC_STATIC,
                code -> code.ldc(constant).areturn());
    }

    public static void main(String[] args) throws Exception {
        byte[] bytes = ClassFile.of().build(ClassDesc.of("ArrayVariables"), builder -> {
            builder.withVersion(55, 0);
            load(builder, "ints", CD_int.arrayType(), CD_VarHandle);
            load(builder, "rows", CD_int.arrayType(2), CD_VarHandle);
            load(builder, "invalid", CD_String, CD_VarHandle);
            load(builder, "wrongResult", CD_int.arrayType(), CD_Object);
        });
        Files.write(Path.of(args[0], "ArrayVariables.class"), bytes);
    }
}
