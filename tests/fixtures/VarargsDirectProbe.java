import java.lang.invoke.*;
import java.lang.reflect.Method;

public class VarargsDirectProbe {
    static Object accept(Object value) { return value; }
    static int length(Object... values) { return values.length; }

    static void inspect(MethodHandle h) {
        System.out.println(h.type() + " " + h.isVarargsCollector() + " " + h.describeConstable().isPresent());
        try {
            MethodHandleInfo info = MethodHandles.lookup().revealDirect(h);
            System.out.println(info.getName() + " " + info.getMethodType());
        } catch (IllegalArgumentException e) {
            System.out.println("indirect");
        }
        try {
            System.out.println(MethodHandles.reflectAs(Method.class, h).getName());
        } catch (IllegalArgumentException e) {
            System.out.println("no member");
        }
    }

    public static void main(String[] args) throws Throwable {
        MethodHandles.Lookup lookup = MethodHandles.lookup();
        MethodHandle accept = lookup.findStatic(VarargsDirectProbe.class, "accept",
                MethodType.methodType(Object.class, Object.class));
        MethodHandle ints = accept.asVarargsCollector(int[].class);
        inspect(accept);
        inspect(ints);
        inspect(ints.asFixedArity());
        System.out.println(accept.asType(ints.type()) == ints.asFixedArity());
        System.out.println(((int[]) ints.invoke(7, 11))[1]);
        MethodHandle length = lookup.findStatic(VarargsDirectProbe.class, "length",
                MethodType.methodType(int.class, Object[].class));
        inspect(length);
        inspect(length.asFixedArity());
        MethodHandle strings = length.asVarargsCollector(String[].class);
        inspect(strings);
        inspect(strings.asFixedArity());
        System.out.println(length.asType(strings.type()) == strings.asFixedArity());
        inspect(accept.asType(MethodType.methodType(String.class, String[].class))
                .asVarargsCollector(String[].class));
        inspect(accept.asType(MethodType.methodType(Object.class, Object[].class))
                .asVarargsCollector(String[].class));
        System.out.println((int) strings.invoke("x", "y"));
        System.out.println((int) strings.invokeExact(new String[]{"x"}));
    }
}
