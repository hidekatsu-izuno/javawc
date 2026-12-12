import java.io.Serializable;
import java.lang.invoke.SerializedLambda;
import java.lang.reflect.Method;
import java.util.function.Supplier;

public class LambdaMetadataProbe {
    static Serializable make(String value) {
        return (Supplier<String> & Serializable) () -> value;
    }

    public static void main(String[] args) throws Exception {
        Serializable fn = make("captured");
        Method m = fn.getClass().getDeclaredMethod("writeReplace");
        m.setAccessible(true);
        SerializedLambda sl = (SerializedLambda) m.invoke(fn);
        System.out.println(sl.getCapturingClass());
        System.out.println(sl.getImplMethodName());
        System.out.println(sl.getImplMethodKind());
        System.out.println(sl.getCapturedArgCount());
        System.out.println(sl.getCapturedArg(0));
        System.out.println(sl.getInstantiatedMethodType());
        try {
            sl.getCapturedArg(-1);
        } catch (ArrayIndexOutOfBoundsException expected) {
            System.out.println("bounds");
        }

        Object[] captures = { "original" };
        SerializedLambda copy = new SerializedLambda(LambdaMetadataProbe.class,
                sl.getFunctionalInterfaceClass(), sl.getFunctionalInterfaceMethodName(),
                sl.getFunctionalInterfaceMethodSignature(), sl.getImplMethodKind(),
                sl.getImplClass(), sl.getImplMethodName(), sl.getImplMethodSignature(),
                sl.getInstantiatedMethodType(), captures);
        captures[0] = "changed";
        System.out.println(copy.getCapturedArg(0));
    }
}
