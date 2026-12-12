import java.lang.invoke.*;

public class MethodHandleInvokerProbe {
    static long sum(int x, long y) { return x + y; }
    static long twice(long x) { return x * 2; }
    static void nothing(int n) { System.out.println(n); }
    static String join(String a, String b) { return a + b; }

    interface Action { void run() throws Throwable; }
    static void fails(Action action) throws Throwable {
        try {
            action.run();
        } catch (RuntimeException ex) {
            System.out.println(ex.getClass().getName());
            return;
        }
        throw new AssertionError();
    }

    public static void main(String[] args) throws Throwable {
        MethodHandles.Lookup lookup = MethodHandles.lookup();
        MethodType type = MethodType.methodType(long.class, int.class, long.class);
        MethodHandle sum = lookup.findStatic(MethodHandleInvokerProbe.class, "sum", type);
        MethodHandle twice = lookup.findStatic(MethodHandleInvokerProbe.class, "twice",
                MethodType.methodType(long.class, long.class));
        MethodHandle exact = MethodHandles.exactInvoker(type);
        System.out.println(exact.type());
        System.out.println(exact == MethodHandles.exactInvoker(sum.type()));
        System.out.println((long) exact.invokeExact(sum, 4, 5000000000L));
        System.out.println((long) exact.bindTo(sum).invokeExact(5, 6L));
        fails(() -> System.out.println((long) exact.invokeExact(twice, 4, 5L)));
        fails(() -> System.out.println((long) exact.invokeExact((MethodHandle) null, 4, 5L)));

        MethodType wide = MethodType.methodType(double.class, int.class);
        MethodHandle adapt = MethodHandles.invoker(wide);
        System.out.println(adapt == MethodHandles.invoker(wide));
        System.out.println((double) adapt.invokeExact(twice, 7));
        System.out.println((double) adapt.invokeExact(MethodHandles.identity(int.class), 7));
        MethodHandle nothing = lookup.findStatic(MethodHandleInvokerProbe.class, "nothing",
                MethodType.methodType(void.class, int.class));
        System.out.println((double) adapt.invokeExact(nothing, 9));
        fails(() -> System.out.println((double) adapt.invokeExact(sum, 4)));

        MethodHandle spread = MethodHandles.spreadInvoker(type, 1);
        System.out.println(spread.type());
        System.out.println((long) spread.invokeExact(sum, 3, new Object[]{4}));
        System.out.println((long) MethodHandles.spreadInvoker(type, 0)
                .invokeExact(sum, new Object[]{(byte) 2, 5000000000L}));
        System.out.println((long) MethodHandles.spreadInvoker(type, 2)
                .invokeExact(sum, 4, 5L, (Object[]) null));
        fails(() -> System.out.println((long) spread.invokeExact(sum, 3, new Object[0])));
        fails(() -> System.out.println((long) spread.invokeExact(sum, 3, (Object[]) null)));
        fails(() -> MethodHandles.spreadInvoker(type, -1));
        fails(() -> MethodHandles.spreadInvoker(type, 3));
        MethodType text = MethodType.methodType(String.class, String.class, String.class);
        MethodHandle join = lookup.findStatic(MethodHandleInvokerProbe.class, "join", text);
        System.out.println((String) MethodHandles.spreadInvoker(text, 1)
                .invokeExact(join, "a", (Object[]) new String[]{"b"}));

        System.out.println(join.invokeWithArguments((Object[]) new String[]{"c", "d"}));
        MethodHandle constant = MethodHandles.constant(String.class, "constant");
        MethodHandle noArgs = MethodHandles.exactInvoker(constant.type());
        System.out.println(noArgs.invokeWithArguments((Object[]) new MethodHandle[]{constant}));
        System.out.println(MethodHandles.invoker(text).invokeWithArguments(join, "e", "f"));
        System.out.println((String) MethodHandles.spreadInvoker(text, 0)
                .bindTo(join).invokeExact(new Object[]{"g", "h"}));
        fails(() -> System.out.println((String) MethodHandles.spreadInvoker(text, 0)
                .invokeExact(join, new Object[]{"a", 1})));

        MethodType limit = MethodType.genericMethodType(253);
        System.out.println(MethodHandles.exactInvoker(limit).type().parameterCount());
        fails(() -> MethodHandles.invoker(limit.changeParameterType(0, long.class)));
        fails(() -> MethodHandles.exactInvoker(limit.changeParameterType(0, double.class)));
        System.out.println(MethodHandles.spreadInvoker(MethodType.genericMethodType(255), 0).type());
    }
}
