import java.lang.classfile.ClassBuilder;
import java.lang.classfile.ClassFile;
import java.lang.constant.ClassDesc;
import java.lang.constant.DirectMethodHandleDesc;
import java.lang.constant.DynamicConstantDesc;
import java.lang.constant.MethodHandleDesc;
import java.lang.constant.MethodTypeDesc;
import java.nio.file.Files;
import java.nio.file.Path;

import static java.lang.constant.ConstantDescs.*;

public final class GenerateHiddenClassDataConstants {
    private static void getter(ClassBuilder builder, String name, DynamicConstantDesc<?> value) {
        var type = value.constantType();
        builder.withMethodBody(name, MethodTypeDesc.of(type), ClassFile.ACC_PUBLIC | ClassFile.ACC_STATIC, code -> {
            code.ldc(value);
            if (type.equals(CD_long)) code.lreturn();
            else code.areturn();
        });
    }

    public static void main(String[] args) throws Exception {
        var whole = MethodHandleDesc.ofMethod(DirectMethodHandleDesc.Kind.STATIC,
                CD_MethodHandles, "classData", MethodTypeDesc.of(CD_Object, CD_MethodHandles_Lookup, CD_String, CD_Class));
        var element = MethodHandleDesc.ofMethod(DirectMethodHandleDesc.Kind.STATIC,
                CD_MethodHandles, "classDataAt", MethodTypeDesc.of(CD_Object, CD_MethodHandles_Lookup, CD_String, CD_Class, CD_int));
        byte[] classfile = ClassFile.of().build(ClassDesc.of("hiddencheck.HiddenClassDataConstants"), builder -> {
            builder.withVersion(61, 0).withFlags(ClassFile.ACC_PUBLIC | ClassFile.ACC_SUPER);
            getter(builder, "whole", DynamicConstantDesc.ofNamed(whole, DEFAULT_NAME, CD_Object));
            getter(builder, "number", DynamicConstantDesc.ofNamed(element, DEFAULT_NAME, CD_long, 0));
            getter(builder, "word", DynamicConstantDesc.ofNamed(element, DEFAULT_NAME, CD_String, 1));
        });
        Files.write(Path.of(args[0]), classfile);
    }
}
