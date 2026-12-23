import java.lang.classfile.ClassFile;
import java.lang.constant.*;
import java.nio.file.*;

import static java.lang.constant.ConstantDescs.*;
import static java.lang.constant.DirectMethodHandleDesc.Kind.STATIC;

public class WriteBootstrapLinks {
    public static void main(String[] args) throws Exception {
        var targets = new String[][] {
            {"java.lang.invoke.StringConcatFactory", "makeConcat"},
            {"java.lang.invoke.LambdaMetafactory", "metafactory"},
            {"java.lang.runtime.ObjectMethods", "bootstrap"},
            {"java.lang.runtime.SwitchBootstraps", "typeSwitch"}
        };
        var bytes = ClassFile.of().build(ClassDesc.of("BootstrapLinks"), builder -> {
            builder.withVersion(52, 0);
            for (int i = 0; i < targets.length; i++) {
                var owner = ClassDesc.of(targets[i][0]);
                // A different library version may lack a referenced method or overload.
                var handle = MethodHandleDesc.ofMethod(STATIC, owner, targets[i][1],
                        MethodTypeDesc.of(CD_CallSite, CD_MethodHandles_Lookup, CD_String));
                var site = DynamicCallSiteDesc.of(handle, "link", MethodTypeDesc.of(CD_String));
                builder.withMethodBody("call" + i, MethodTypeDesc.of(CD_String), ClassFile.ACC_STATIC,
                        code -> code.invokedynamic(site).areturn());
            }
            // The same descriptor is a valid intrinsic from Java 9 onwards.
            // An interface reference to the class still has to fail at linkage.
            var concatType = MethodTypeDesc.of(CD_CallSite, CD_MethodHandles_Lookup, CD_String, CD_MethodType);
            for (var kind : new DirectMethodHandleDesc.Kind[]{STATIC, DirectMethodHandleDesc.Kind.INTERFACE_STATIC}) {
                var handle = MethodHandleDesc.ofMethod(kind, ClassDesc.of(targets[0][0]), "makeConcat", concatType);
                var site = DynamicCallSiteDesc.of(handle, "link", MethodTypeDesc.of(CD_String, CD_int));
                builder.withMethodBody(kind == STATIC ? "call4" : "call5", MethodTypeDesc.of(CD_String),
                        ClassFile.ACC_STATIC, code -> code.iconst_5().invokedynamic(site).areturn());
            }
        });
        Files.write(Path.of(args[0], "BootstrapLinks.class"), bytes);
    }
}
