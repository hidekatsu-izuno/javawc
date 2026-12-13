import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;

public class WhileLoopProbe {
    static int calls;
    public static int start(int limit) { calls++; return limit - 3; }
    public static boolean below(int value, int limit) { return value < limit; }
    public static int step(int value, int limit, int delta) {
        if (delta == 0) throw new IllegalStateException("no progress");
        return value + delta;
    }
    public static void reset() { calls = 0; }
    public static void add(int delta) { calls += delta; }
    public static boolean again() { return calls < 5; }
    public static boolean missing(String text) { return text == null; }
    public static String text(String previous) { return "set"; }

    static MethodHandle find(String name, Class<?> result, Class<?>... args) throws Exception {
        return MethodHandles.lookup().findStatic(WhileLoopProbe.class, name,
                MethodType.methodType(result, args));
    }

    static void reject(MethodHandle init, MethodHandle pred, MethodHandle body) {
        try {
            MethodHandles.whileLoop(init, pred, body);
            System.out.println("accepted");
        } catch (IllegalArgumentException | NullPointerException ex) {
            System.out.println(ex.getClass().getName());
        }
    }

    public static void main(String[] args) throws Throwable {
        MethodHandle init = find("start", int.class, int.class);
        MethodHandle pred = find("below", boolean.class, int.class, int.class);
        MethodHandle body = find("step", int.class, int.class, int.class, int.class);
        MethodHandle loop = MethodHandles.whileLoop(init, pred, body);
        System.out.println((int) loop.invokeExact(10, 2));
        System.out.println(loop.invokeWithArguments(8, 3));
        System.out.println(calls);
        MethodHandle pre = MethodHandles.whileLoop(null, pred, body);
        MethodHandle post = MethodHandles.doWhileLoop(null, body, pred);
        System.out.println((int) pre.invokeExact(0, 2));
        System.out.println((int) post.invokeExact(0, 2));
        System.out.println((int) post.invokeExact(11, 3));
        MethodHandle byOne = MethodHandles.insertArguments(pre, 1, 1);
        System.out.println((int) byOne.invokeExact(12000));
        try {
            pre.invokeWithArguments(1, 0);
        } catch (IllegalStateException ex) {
            System.out.println(ex.getMessage());
        }
        MethodHandle reset = find("reset", void.class);
        MethodHandle add = find("add", void.class, int.class);
        MethodHandle again = find("again", boolean.class);
        MethodHandles.whileLoop(reset, again, add).invokeExact(2);
        System.out.println(calls);
        MethodHandles.doWhileLoop(null, add, again).invokeExact(3);
        System.out.println(calls);
        MethodHandle missing = find("missing", boolean.class, String.class);
        MethodHandle text = find("text", String.class, String.class);
        System.out.println((String) MethodHandles.whileLoop(null, missing, text).invokeExact());
        reject(init, null, body);
        reject(init, pred, null);
        reject(reset, pred, body);
        reject(init, body, body);
        reject(init, missing, body);
        reject(body, pred, body);
        reject(null, again, MethodHandles.constant(int.class, 1));
        reject(null, again, MethodHandles.constant(String.class, "x").asType(
                MethodType.methodType(Object.class)));
        reject(null, again, MethodHandles.dropArguments(
                MethodHandles.constant(int.class, 1), 0, long.class));
    }
}
