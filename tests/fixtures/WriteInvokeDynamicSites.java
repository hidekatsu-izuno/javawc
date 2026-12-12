import java.lang.classfile.ClassFile;
import java.lang.constant.*;
import java.nio.file.*;
import static java.lang.constant.ConstantDescs.*;

public class WriteInvokeDynamicSites {
    public static void main(String[] args) throws Exception {
        ClassDesc owner = ClassDesc.of("InvokeDynamicProbe");
        MethodTypeDesc type = MethodTypeDesc.of(CD_int, CD_int);
        var bootstrap = MethodHandleDesc.ofMethod(DirectMethodHandleDesc.Kind.STATIC, owner,
                "bootstrap", MethodTypeDesc.of(CD_CallSite, CD_MethodHandles_Lookup, CD_String,
                        CD_MethodType, CD_MethodHandle, CD_int));
        var target = MethodHandleDesc.ofMethod(DirectMethodHandleDesc.Kind.STATIC, owner, "twice", type);
        byte[] bytes = ClassFile.of().build(ClassDesc.of("DynamicSites"), builder -> {
            builder.withVersion(52, 0);
            var collect = MethodHandleDesc.ofMethod(DirectMethodHandleDesc.Kind.STATIC, owner,
                    "collect", MethodTypeDesc.of(CD_Object, CD_MethodHandles_Lookup, CD_String,
                            CD_MethodType, CD_Object.arrayType()));
            var wide = MethodTypeDesc.of(CD_String, CD_long);
            var text = MethodHandleDesc.ofMethod(DirectMethodHandleDesc.Kind.STATIC, owner, "describe", wide);
            var describe = DynamicCallSiteDesc.of(collect, "describe", wide, "label", wide, text);
            builder.withMethodBody("describe", wide, ClassFile.ACC_STATIC,
                    code -> code.lload(0).invokedynamic(describe).areturn());
            for (String name : new String[]{"first", "second", "change", "fail", "wrong"}) {
                String symbol = name.equals("second") ? "first" : name;
                var site = DynamicCallSiteDesc.of(bootstrap, symbol, type, target, 42);
                builder.withMethodBody(name, type, ClassFile.ACC_STATIC,
                        code -> code.iload(0).invokedynamic(site).ireturn());
            }
        });
        Files.write(Path.of(args[0], "DynamicSites.class"), bytes);
    }
}
