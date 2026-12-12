import java.lang.invoke.MethodHandle;
import static java.lang.invoke.MethodHandles.*;
import static java.lang.invoke.MethodType.methodType;

public class HandleFinallyProbe {
    static final IllegalArgumentException problem = new IllegalArgumentException("problem");
    static final IllegalStateException replacement = new IllegalStateException("replacement");
    static int calls;
    public static long target(int x, long y) {
        if (x < 0) throw problem;
        return x + y;
    }
    public static long cleanup(Throwable t, long result, int x) {
        calls++;
        System.out.println((t == problem) + "/" + result + "/" + x);
        if (x == -2 || x == 2) throw replacement;
        return result + 1;
    }
    public static long recover(Throwable t) { return t == problem ? 42L : 43L; }
    public static void run(boolean fail) { if (fail) throw problem; }
    public static void after(Throwable t, boolean fail) { System.out.println(fail == (t == problem)); }
    public static String finish(Throwable t, String s) {
        System.out.println((t == problem) + "/" + s);
        return s == null ? "empty" : s + "!";
    }
    public static long bad(Object t, long n) { return 0; }
    public static long badPrefix(Throwable t, long n, long x) { return 0; }
    public static long badResult(Throwable t, int n) { return 0; }
    static MethodHandle find(String name, Class<?> result, Class<?>... params) throws Exception {
        return lookup().findStatic(HandleFinallyProbe.class, name, methodType(result, params));
    }
    static void reject(MethodHandle target, MethodHandle cleanup) {
        try {
            tryFinally(target, cleanup);
            System.out.println("accepted");
        } catch (RuntimeException e) {
            System.out.println(e.getClass().getName());
        }
    }
    public static void main(String[] args) throws Throwable {
        MethodHandle target = find("target", long.class, int.class, long.class);
        MethodHandle cleanup = find("cleanup", long.class, Throwable.class, long.class, int.class);
        MethodHandle wrapped = tryFinally(target, cleanup);
        System.out.println((long) wrapped.invokeExact(1, 4L));
        for (int x : new int[]{-1, -2, 2}) {
            try {
                System.out.println((long) wrapped.invokeExact(x, 9L));
            } catch (RuntimeException e) {
                System.out.println((e == problem) + "/" + (e == replacement));
            }
        }
        MethodHandle caught = catchException(wrapped, RuntimeException.class,
                find("recover", long.class, Throwable.class));
        System.out.println((long) caught.invokeExact(-1, 1L));
        System.out.println((long) caught.invokeExact(-2, 1L));
        System.out.println(calls);
        MethodHandle after = find("after", void.class, Throwable.class, boolean.class);
        MethodHandle run = tryFinally(find("run", void.class, boolean.class), after);
        run.invokeExact(false);
        try { run.invokeExact(true); } catch (IllegalArgumentException e) { System.out.println(e == problem); }
        MethodHandle finish = find("finish", String.class, Throwable.class, String.class);
        System.out.println((String) tryFinally(constant(String.class, "ok"), finish).invokeExact());
        MethodHandle fail = throwException(String.class, IllegalArgumentException.class).bindTo(problem);
        try {
            System.out.println((String) tryFinally(fail, finish).invokeExact());
        } catch (IllegalArgumentException e) { System.out.println(e == problem); }
        reject(target, after);
        reject(target, find("bad", long.class, Object.class, long.class));
        reject(target, find("badResult", long.class, Throwable.class, int.class));
        reject(target, find("badPrefix", long.class, Throwable.class, long.class, long.class));
        reject(target, constant(long.class, 1L));
        reject(target, null);
    }
}
