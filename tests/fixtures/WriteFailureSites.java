import java.lang.classfile.ClassFile;
import java.lang.constant.*;
import java.nio.file.*;
import static java.lang.constant.ConstantDescs.*;

public class WriteFailureSites {
    public static void main(String[] args) throws Exception {
        boolean constant = args[1].equals("constant");
        var owner = ClassDesc.of("BootstrapFailureProbe");
        var type = MethodTypeDesc.of(CD_int, CD_int);
        var bootstrap = MethodHandleDesc.ofMethod(DirectMethodHandleDesc.Kind.STATIC, owner,
                "bootstrap", MethodTypeDesc.of(CD_Object, CD_MethodHandles_Lookup, CD_String, CD_Object));
        byte[] bytes = ClassFile.of().build(ClassDesc.of("FailureSites"), builder -> {
            builder.withVersion(constant ? 55 : 52, 0);
            for (String name : new String[]{"plain", "custom", "customError", "nested", "missing",
                    "assertion", "nullSite", "nullMessage", "wrong", "explicit", "other",
                    "application", "array", "narrow", "booleanValue"}) {
                builder.withMethodBody(name, type, ClassFile.ACC_STATIC, code -> {
                    if (constant) {
                        code.ldc(DynamicConstantDesc.ofNamed(bootstrap, name, CD_int)).ireturn();
                    } else {
                        code.iload(0).invokedynamic(DynamicCallSiteDesc.of(bootstrap, name, type)).ireturn();
                    }
                });
            }
        });
        Files.write(Path.of(args[0], "FailureSites.class"), bytes);
    }
}
