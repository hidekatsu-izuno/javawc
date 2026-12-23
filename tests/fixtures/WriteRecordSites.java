import java.lang.classfile.ClassFile;
import java.lang.constant.*;
import java.nio.file.*;
import static java.lang.constant.ConstantDescs.*;
import static java.lang.constant.DirectMethodHandleDesc.Kind.STATIC;

public class WriteRecordSites {
    public static void main(String[] args) throws Exception {
        var owner = ClassDesc.of("RecordSitesProbe");
        var bootstrap = MethodHandleDesc.ofMethod(STATIC, ClassDesc.of("java.lang.runtime.ObjectMethods"),
                "bootstrap", MethodTypeDesc.of(CD_Object, CD_MethodHandles_Lookup, CD_String,
                        ClassDesc.of("java.lang.invoke.TypeDescriptor"), CD_Class, CD_String,
                        CD_MethodHandle.arrayType()));
        var resolver = MethodHandleDesc.ofMethod(STATIC, owner, "resolve",
                MethodTypeDesc.of(CD_Object, CD_MethodHandles_Lookup, CD_String, CD_Class));
        var getter = MethodHandleDesc.ofMethod(STATIC, owner, "value", MethodTypeDesc.of(CD_int, owner));
        var label = DynamicConstantDesc.ofNamed(resolver, "label", CD_String);
        var accessor = DynamicConstantDesc.ofNamed(resolver, "accessor", CD_MethodHandle);
        var text = MethodTypeDesc.of(CD_String, owner);
        var sites = new DynamicCallSiteDesc[]{
            DynamicCallSiteDesc.of(bootstrap, "toString", text, owner, label, getter),
            DynamicCallSiteDesc.of(bootstrap, "toString", text, owner, "computed", accessor),
            DynamicCallSiteDesc.of(bootstrap, "toString", text, owner, "a;b", getter),
            DynamicCallSiteDesc.of(bootstrap, "hashCode", text, owner, "", getter),
            DynamicCallSiteDesc.of(bootstrap, "unknown", text, owner, "", getter),
            DynamicCallSiteDesc.of(bootstrap, "equals", text, owner, ""),
            DynamicCallSiteDesc.of(bootstrap, "toString", text, owner),
            DynamicCallSiteDesc.of(bootstrap, "toString", text, owner, "literal", getter),
        };
        var bytes = ClassFile.of().build(ClassDesc.of("RecordSites"), builder -> {
            builder.withVersion(61, 0);
            for (int i = 0; i < sites.length; i++) {
                var site = sites[i];
                builder.withMethodBody("call" + i, text, ClassFile.ACC_STATIC,
                        code -> code.aload(0).invokedynamic(site).areturn());
            }
        });
        Files.write(Path.of(args[0], "RecordSites.class"), bytes);
    }
}
