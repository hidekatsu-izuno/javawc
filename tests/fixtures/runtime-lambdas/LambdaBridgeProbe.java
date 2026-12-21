import java.lang.invoke.*;
import java.lang.reflect.Method;

public class LambdaBridgeProbe {
    public interface Mapper { Object map(Object value); }

    public static String echo(String input) { return "[" + input + "]"; }
    public static String join(String prefix, String input) { return prefix + input; }

    public static void main(String[] args) throws Throwable {
        MethodHandles.Lookup lookup = MethodHandles.lookup();
        MethodType erased = MethodType.methodType(Object.class, Object.class);
        MethodType strings = MethodType.methodType(String.class, String.class);
        MethodType chars = MethodType.methodType(CharSequence.class, CharSequence.class);
        MethodHandle echo = lookup.findStatic(LambdaBridgeProbe.class, "echo", strings);
        MethodHandle join = lookup.findStatic(LambdaBridgeProbe.class, "join",
                MethodType.methodType(String.class, String.class, String.class));
        CallSite site = LambdaMetafactory.altMetafactory(lookup, "map",
                MethodType.methodType(Mapper.class), erased, echo, strings,
                LambdaMetafactory.FLAG_BRIDGES, 2, strings, chars);
        Mapper first = (Mapper) site.getTarget().invokeExact();
        Method bridge = first.getClass().getDeclaredMethod("map", String.class);
        System.out.println(bridge.isBridge());
        System.out.println(bridge.getReturnType() == String.class);
        System.out.println(bridge.invoke(first, "bridge"));
        Method second = first.getClass().getDeclaredMethod("map", CharSequence.class);
        System.out.println(second.invoke(first, "second"));
        System.out.println(first.map("erased"));

        MethodHandle factory = LambdaMetafactory.altMetafactory(lookup, "map",
                MethodType.methodType(Mapper.class, String.class), erased, join, strings,
                LambdaMetafactory.FLAG_BRIDGES, 1, strings).getTarget();
        Mapper a = (Mapper) factory.invokeExact("a:");
        Mapper b = (Mapper) factory.invokeExact("b:");
        System.out.println(a.getClass() == b.getClass());
        System.out.println(first.getClass() == a.getClass());
        MethodHandle another = LambdaMetafactory.altMetafactory(lookup, "map",
                MethodType.methodType(Mapper.class, String.class), erased, join, strings,
                LambdaMetafactory.FLAG_BRIDGES, 1, strings).getTarget();
        Mapper c = (Mapper) another.invokeExact("c:");
        System.out.println(a.getClass() == c.getClass());
        System.out.println(a.getClass().getName().equals(c.getClass().getName()));
        System.out.println(a.getClass().isSynthetic());
        System.out.println(java.lang.reflect.Proxy.isProxyClass(a.getClass()));
        try {
            System.out.println(Class.class.getMethod("isHidden").invoke(a.getClass()));
            System.out.println(a.getClass().getCanonicalName() == null);
        } catch (NoSuchMethodException legacy) {
            System.out.println("legacy");
        }
        Mapper plain = (Mapper) LambdaMetafactory.metafactory(lookup, "map",
                MethodType.methodType(Mapper.class), erased, echo, strings).getTarget().invokeExact();
        System.out.println(plain.getClass().isSynthetic());
        System.out.println(java.lang.reflect.Proxy.isProxyClass(plain.getClass()));
        System.out.println(plain.map("plain"));
        Method captured = a.getClass().getDeclaredMethod("map", String.class);
        System.out.println(captured.invoke(a, "one"));
        System.out.println(captured.invoke(b, "two"));
        try { a.getClass().getDeclaredMethod("map", CharSequence.class); }
        catch (NoSuchMethodException expected) { System.out.println("isolated"); }
    }
}
