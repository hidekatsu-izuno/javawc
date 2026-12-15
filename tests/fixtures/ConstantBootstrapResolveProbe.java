import java.lang.constant.*;
import java.lang.invoke.*;
import static java.lang.constant.ConstantDescs.*;

public class ConstantBootstrapResolveProbe {
    private static void resolve(DirectMethodHandleDesc desc) throws Exception {
        MethodHandle handle = (MethodHandle) desc.resolveConstantDesc(MethodHandles.lookup());
        System.out.println(desc.methodName() + "/" + handle.type().toMethodDescriptorString()
                + "/" + handle.isVarargsCollector());
    }

    public static void main(String[] args) throws Throwable {
        resolve(BSM_PRIMITIVE_CLASS);
        resolve(BSM_ENUM_CONSTANT);
        resolve(BSM_NULL_CONSTANT);
        resolve(BSM_GET_STATIC_FINAL);
        resolve(BSM_VARHANDLE_FIELD);
        resolve(BSM_VARHANDLE_STATIC_FIELD);
        resolve(BSM_VARHANDLE_ARRAY);
        resolve(BSM_INVOKE);
        resolve(BSM_EXPLICIT_CAST);
        for (String name : new String[]{"BSM_CLASS_DATA", "BSM_CLASS_DATA_AT"}) {
            try {
                resolve((DirectMethodHandleDesc) ConstantDescs.class.getField(name).get(null));
            } catch (NoSuchFieldException absent) {
                System.out.println("absent");
            }
        }
        ConstantDesc generic = BSM_PRIMITIVE_CLASS;
        MethodHandles.Lookup lookup = MethodHandles.lookup();
        MethodHandle h = (MethodHandle) generic.resolveConstantDesc(lookup);
        System.out.println((Class<?>) h.invokeExact(lookup, "I", Class.class));
    }
}
