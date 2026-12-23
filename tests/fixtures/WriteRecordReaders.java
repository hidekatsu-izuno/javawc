import java.lang.classfile.ClassFile;
import java.lang.constant.*;
import java.nio.file.*;
import static java.lang.constant.ConstantDescs.*;
import static java.lang.constant.DirectMethodHandleDesc.Kind.*;

public class WriteRecordReaders {
    public static void main(String[] args) throws Exception {
        var owner = ClassDesc.of("Sample");
        var bootstrap = MethodHandleDesc.ofMethod(STATIC, ClassDesc.of("java.lang.runtime.ObjectMethods"),
                "bootstrap", MethodTypeDesc.of(CD_Object, CD_MethodHandles_Lookup, CD_String,
                        ClassDesc.of("java.lang.invoke.TypeDescriptor"), CD_Class, CD_String,
                        CD_MethodHandle.arrayType()));
        var getters = new MethodHandleDesc[]{
            MethodHandleDesc.ofField(GETTER, owner, "data", CD_int),
            MethodHandleDesc.ofMethod(VIRTUAL, owner, "get", MethodTypeDesc.of(CD_int)),
            MethodHandleDesc.ofMethod(STATIC, ClassDesc.of("Helper"), "read", MethodTypeDesc.of(CD_int, owner))
        };
        var type = MethodTypeDesc.of(CD_String, owner);
        var bytes = ClassFile.of().build(ClassDesc.of("RecordReaders"), builder -> {
            builder.withVersion(61, 0);
            for (int i = 0; i < getters.length; i++) {
                var site = DynamicCallSiteDesc.of(bootstrap, "toString", type, owner, "n", getters[i]);
                builder.withMethodBody("call" + i, type, ClassFile.ACC_STATIC,
                        code -> code.aload(0).invokedynamic(site).areturn());
            }
        });
        Files.write(Path.of(args[0], "RecordReaders.class"), bytes);
    }
}
