import java.lang.classfile.ClassFile;
import java.lang.constant.*;
import java.nio.file.*;
import static java.lang.constant.ConstantDescs.*;
import static java.lang.constant.DirectMethodHandleDesc.Kind.*;

public class WriteLambdaShapes {
    public static void main(String[] args) throws Exception {
        var owner = ClassDesc.of("LambdaShapesProbe");
        var meta = ClassDesc.of("java.lang.invoke.LambdaMetafactory");
        var bootstrap = MethodHandleDesc.ofMethod(STATIC, meta, "metafactory", MethodTypeDesc.of(
                CD_CallSite, CD_MethodHandles_Lookup, CD_String, CD_MethodType,
                CD_MethodType, CD_MethodHandle, CD_MethodType));
        var alt = MethodHandleDesc.ofMethod(STATIC, meta, "altMetafactory", MethodTypeDesc.of(
                CD_CallSite, CD_MethodHandles_Lookup, CD_String, CD_MethodType, CD_Object.arrayType()));
        var task = MethodTypeDesc.of(ClassDesc.of("java.lang.Runnable"));
        var supplier = MethodTypeDesc.of(ClassDesc.of("java.util.function.IntSupplier"));
        var empty = MethodTypeDesc.of(CD_void);
        var one = MethodTypeDesc.of(CD_void, CD_int);
        var number = MethodTypeDesc.of(CD_int);
        var string = MethodTypeDesc.of(CD_String);
        var nothing = MethodHandleDesc.ofMethod(STATIC, owner, "nothing", empty);
        var integer = MethodHandleDesc.ofMethod(STATIC, owner, "number", number);
        var wide = MethodHandleDesc.ofMethod(STATIC, owner, "wide", MethodTypeDesc.of(CD_long));
        var take = MethodHandleDesc.ofMethod(STATIC, owner, "take", MethodTypeDesc.of(CD_void, CD_long));
        var instance = MethodHandleDesc.ofMethod(VIRTUAL, owner, "instance", empty);
        var sites = new DynamicCallSiteDesc[] {
            DynamicCallSiteDesc.of(bootstrap, "run", task, empty, take, empty),
            DynamicCallSiteDesc.of(bootstrap, "run", task, empty, instance, empty),
            DynamicCallSiteDesc.of(bootstrap, "run", task, empty, nothing, one),
            DynamicCallSiteDesc.of(alt, "run", task, empty, nothing, empty, 4, 1, one),
            DynamicCallSiteDesc.of(bootstrap, "getAsInt", supplier, number, nothing, number),
            DynamicCallSiteDesc.of(bootstrap, "getAsInt", supplier, number, wide, number),
            DynamicCallSiteDesc.of(bootstrap, "get", MethodTypeDesc.of(ClassDesc.of("java.util.function.Supplier")), string, integer, string),
            DynamicCallSiteDesc.of(bootstrap, "run", task.insertParameterTypes(0, CD_int), empty, take, empty),
            DynamicCallSiteDesc.of(bootstrap, "run", task, empty, take, empty),
            DynamicCallSiteDesc.of(bootstrap, "run", task, empty, integer, empty),
            DynamicCallSiteDesc.of(bootstrap, "run", task),
            DynamicCallSiteDesc.of(bootstrap, "run", task, empty),
            DynamicCallSiteDesc.of(alt, "run", task),
            DynamicCallSiteDesc.of(alt, "run", task, empty),
            DynamicCallSiteDesc.of(alt, "run", task, empty, nothing),
            DynamicCallSiteDesc.of(alt, "run", task, empty, nothing, empty),
            DynamicCallSiteDesc.of(alt, "run", task, empty, nothing, empty, 8),
            DynamicCallSiteDesc.of(alt, "run", task, empty, nothing, empty, 0, 1),
            DynamicCallSiteDesc.of(alt, "run", task, empty, nothing, empty, 2),
            DynamicCallSiteDesc.of(alt, "run", task, empty, nothing, empty, 2, -1),
            DynamicCallSiteDesc.of(alt, "run", task, empty, nothing, empty, 2, 1),
            DynamicCallSiteDesc.of(alt, "run", task, empty, nothing, empty, 2, 1, empty),
            DynamicCallSiteDesc.of(alt, "run", task, empty, nothing, empty, 4),
            DynamicCallSiteDesc.of(alt, "run", task, empty, nothing, empty, 4, -1),
            DynamicCallSiteDesc.of(alt, "run", task, empty, nothing, empty, 4, 1),
            DynamicCallSiteDesc.of(alt, "run", task, empty, nothing, empty, 4, 1, CD_String),
            DynamicCallSiteDesc.of(alt, "run", task, empty, nothing, empty, "wrong"),
            DynamicCallSiteDesc.of(alt, "run", task, empty, nothing, empty, 2, 0, 4),
            DynamicCallSiteDesc.of(alt, "run", task, empty, nothing, empty, 6, 1, ClassDesc.of("java.io.Serializable"), 0),
            DynamicCallSiteDesc.of(alt, "run", task, empty, nothing, empty, 6, 1, ClassDesc.of("java.io.Serializable"), 1),
            DynamicCallSiteDesc.of(alt, "run", task, empty, nothing, empty, 2, "wrong"),
            DynamicCallSiteDesc.of(alt, "run", task, CD_String, nothing, empty, 0),
            DynamicCallSiteDesc.of(alt, "run", task, empty, CD_String, empty, 0),
            DynamicCallSiteDesc.of(alt, "run", task, empty, nothing, CD_String, 0)
        };
        var bytes = ClassFile.of().build(ClassDesc.of("LambdaShapes"), builder -> {
            builder.withVersion(52, 0);
            // FLAG_SERIALIZABLE | FLAG_MARKERS. The marker already extends
            // Serializable, so the proxy should have only two direct interfaces.
            var marked = DynamicCallSiteDesc.of(alt, "run", task, empty,
                    MethodHandleDesc.ofMethod(STATIC, owner, "increment", empty),
                    empty, 3, 1, ClassDesc.of("LambdaShapesProbe$Marker"));
            builder.withMethodBody("marked", task, ClassFile.ACC_STATIC,
                    code -> code.invokedynamic(marked).areturn());
            for (int i = 0; i < sites.length; i++) {
                var site = sites[i];
                builder.withMethodBody("call" + i, empty, ClassFile.ACC_STATIC, code -> {
                    if (site.invocationType().parameterCount() == 1) code.iconst_1();
                    code.invokedynamic(site).pop().return_();
                });
            }
        });
        Files.write(Path.of(args[0], "LambdaShapes.class"), bytes);
    }
}
