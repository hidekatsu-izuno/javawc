import java.io.IOException;
import java.lang.reflect.InvocationHandler;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;
import java.util.function.Predicate;

public final class ProxyDefaultProbe {
    private static final IOException ERROR = new IOException("default");
    private static final ClassCastException BODY_CAST = new ClassCastException("body");
    private static int writes;

    public interface Parent {
        String prefix();

        default String message(long value, String text) {
            return prefix() + value + text;
        }

        default void record() {
            ++writes;
        }

        default void checked() throws IOException {
            throw ERROR;
        }

        default void badCast() {
            throw BODY_CAST;
        }

        default int number() {
            return 5;
        }

        static int utility() {
            return 1;
        }
    }

    public interface Inherited extends Parent {}

    public interface Overridden extends Parent {
        @Override default int number() {
            return 9;
        }
    }

    public interface Reabstracted extends Parent {
        @Override int number();
    }

    public interface Other {
        default int number() {
            return 12;
        }
    }

    private static Object forward(Object proxy, Method method, Object[] args) throws Throwable {
        if (method.getName().equals("prefix")) return "prefix:";
        return InvocationHandler.invokeDefault(proxy, method, args);
    }

    private static Object proxy(Class<?>... types) {
        return Proxy.newProxyInstance(ProxyDefaultProbe.class.getClassLoader(),
                types, ProxyDefaultProbe::forward);
    }

    public static void main(String[] args) throws Throwable {
        Parent inherited = (Parent) proxy(Inherited.class);
        Method message = Parent.class.getMethod("message", long.class, String.class);
        Method number = Parent.class.getMethod("number");
        System.out.println(inherited.message(3, "!"));
        System.out.println(InvocationHandler.invokeDefault(inherited, message, (byte) 4, "x"));
        System.out.println(InvocationHandler.invokeDefault(inherited, number, (Object[]) null));
        System.out.println((InvocationHandler.invokeDefault(inherited, Parent.class.getMethod("record")) == null)
                + ":" + writes);
        try {
            inherited.checked();
        } catch (IOException failure) {
            System.out.println("same checked " + (failure == ERROR));
        }
        try {
            inherited.badCast();
        } catch (ClassCastException failure) {
            System.out.println("same cast " + (failure == BODY_CAST));
        }

        Parent overridden = (Parent) proxy(Overridden.class);
        System.out.println(overridden.number());
        rejects(overridden, number, new Object[0]);
        rejects(proxy(Reabstracted.class), number, new Object[0]);
        System.out.println(InvocationHandler.invokeDefault(proxy(Overridden.class, Parent.class), number));

        Object competing = proxy(Parent.class, Other.class);
        System.out.println(InvocationHandler.invokeDefault(competing, Other.class.getMethod("number")));
        rejects(inherited, Other.class.getMethod("number"), new Object[0]);
        rejects(inherited, Parent.class.getMethod("prefix"), new Object[0]);
        rejects(inherited, Parent.class.getMethod("utility"), new Object[0]);
        rejects(new Object(), number, new Object[0]);
        rejects(inherited, message, new Object[] {1});
        rejects(inherited, message, new Object[] {null, "x"});
        rejects(inherited, message, new Object[] {1.5, "x"});
        rejects(inherited, message, new Object[] {1, new Object()});

        try {
            InvocationHandler.invokeDefault(inherited, null);
        } catch (NullPointerException expected) {
            System.out.println("null method");
        }
        try {
            InvocationHandler.invokeDefault(null, number);
        } catch (NullPointerException expected) {
            System.out.println("null proxy");
        }

        @SuppressWarnings("unchecked")
        Predicate<String> predicate = (Predicate<String>) Proxy.newProxyInstance(
                ProxyDefaultProbe.class.getClassLoader(), new Class<?>[] {Predicate.class},
                (receiver, method, values) -> method.isDefault()
                        ? InvocationHandler.invokeDefault(receiver, method, values)
                        : "yes".equals(values[0]));
        System.out.println("builtin " + predicate.negate().test("no") + ":" + predicate.negate().test("yes"));
        Method reflected = InvocationHandler.class.getMethod(
                "invokeDefault", Object.class, Method.class, Object[].class);
        System.out.println("reflective " + reflected.invoke(null, inherited, number, new Object[0]));
    }

    private static void rejects(Object receiver, Method method, Object[] args) throws Throwable {
        try {
            InvocationHandler.invokeDefault(receiver, method, args);
            throw new AssertionError("default method should be rejected");
        } catch (IllegalArgumentException failure) {
            System.out.println(failure.getMessage());
            Throwable cause = failure.getCause();
            if (cause != null) System.out.println(cause.getMessage());
            System.out.println("rejected " + (cause == null ? "-" : cause.getClass().getSimpleName()));
        }
    }
}
