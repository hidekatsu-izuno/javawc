import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.lang.invoke.WrongMethodTypeException;

public class HandleConversionProbe {
    static int calls;
    public static long count(int value) { calls++; return value; }
    public static void touch() { calls++; }

    public static void main(String[] args) throws Throwable {
        MethodHandles.Lookup lookup = MethodHandles.lookup();
        MethodHandle count = lookup.findStatic(HandleConversionProbe.class, "count",
                MethodType.methodType(long.class, int.class));
        try {
            System.out.println((int) count.invoke(1));
        } catch (WrongMethodTypeException expected) {
            System.out.println("return rejected " + calls);
        }
        try {
            count.invoke(1L);
        } catch (WrongMethodTypeException expected) {
            System.out.println("argument rejected " + calls);
        }
        try {
            count.invokeWithArguments((Object) null);
        } catch (NullPointerException expected) {
            System.out.println("null argument " + calls);
        }
        try {
            count.invokeWithArguments("wrong");
        } catch (ClassCastException expected) {
            System.out.println("argument cast " + calls);
        }
        System.out.println((double) count.invoke((byte) 7));
        System.out.println((Number) count.invoke(4));
        MethodHandle touch = lookup.findStatic(HandleConversionProbe.class, "touch",
                MethodType.methodType(void.class));
        System.out.println((long) touch.invoke());
        System.out.println((boolean) touch.invoke());
        System.out.println((String) touch.invoke() == null);
        System.out.println(calls);
        MethodHandle identity = MethodHandles.identity(Object.class);
        try {
            System.out.println((long) identity.invoke((Object) null));
        } catch (NullPointerException expected) {
            System.out.println("null result");
        }
        try {
            System.out.println((String) identity.invoke(1));
        } catch (ClassCastException expected) {
            System.out.println("result cast");
        }
    }
}
