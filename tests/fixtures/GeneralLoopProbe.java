import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;

public class GeneralLoopProbe {
    static int calls;
    public static int increment(int i) { return i + 1; }
    public static long add(int i, long sum) { return sum + i; }
    public static boolean within(int i, long sum, int limit) { return i <= limit; }
    public static boolean below(int i, long sum) { return sum < 10; }
    public static long result(int i, long sum) { return sum; }
    public static long early(int i) { return -i; }
    public static void tick() { calls++; }
    public static boolean again() { return calls < 3; }
    public static void fail() { throw new IllegalStateException("step"); }
    public static String append(String s) { return s + "x"; }
    public static boolean shortText(String s) { return s.length() < 4; }
    public static boolean less(int i, int limit) { return i < limit; }
    public static int from(int n) { return n + 1; }

    static MethodHandle find(String name, Class<?> result, Class<?>... args) throws Exception {
        return MethodHandles.lookup().findStatic(GeneralLoopProbe.class, name,
                MethodType.methodType(result, args));
    }
    static void reject(MethodHandle[]... clauses) {
        try {
            MethodHandles.loop(clauses);
            System.out.println("accepted");
        } catch (IllegalArgumentException ex) {
            System.out.println("rejected");
        }
    }
    public static void main(String[] args) throws Throwable {
        MethodHandle inc = find("increment", int.class, int.class);
        MethodHandle add = find("add", long.class, int.class, long.class);
        MethodHandle within = find("within", boolean.class, int.class, long.class, int.class);
        MethodHandle below = find("below", boolean.class, int.class, long.class);
        MethodHandle result = find("result", long.class, int.class, long.class);
        MethodHandle early = find("early", long.class, int.class);
        MethodHandle[][] clauses = {{null, inc, within, result}, {null, add, below, early}};
        MethodHandle total = MethodHandles.loop(clauses);
        clauses[0][1] = null;
        clauses[1] = null;
        System.out.println((long) total.invokeExact(3));
        System.out.println((long) total.invokeExact(6));
        System.out.println(total.invokeWithArguments(0));
        MethodHandle tick = find("tick", void.class);
        MethodHandle again = find("again", boolean.class);
        MethodHandle sideEffects = MethodHandles.loop(new MethodHandle[0],
                new MethodHandle[]{null, null}, new MethodHandle[]{tick, tick, again});
        sideEffects.invokeExact();
        System.out.println(calls);
        calls = 0;
        MethodHandle mixed = MethodHandles.loop(new MethodHandle[]{null, tick},
                new MethodHandle[]{null, inc, find("less", boolean.class, int.class, int.class),
                        MethodHandles.identity(int.class)});
        System.out.println((int) mixed.invokeExact(12000));
        System.out.println(calls);
        MethodHandle text = MethodHandles.loop(new MethodHandle[]{
                MethodHandles.constant(String.class, "a"), find("append", String.class, String.class),
                find("shortText", boolean.class, String.class), MethodHandles.identity(String.class)});
        System.out.println((String) text.invokeExact());
        MethodHandle stop = MethodHandles.constant(boolean.class, false);
        MethodHandle unchanged = MethodHandles.loop(new MethodHandle[]{
                find("from", int.class, int.class), null, stop, MethodHandles.identity(int.class)});
        System.out.println((int) unchanged.invokeExact(41));
        try {
            MethodHandles.loop(new MethodHandle[]{null, find("fail", void.class), stop}).invokeExact();
        } catch (IllegalStateException ex) {
            System.out.println(ex.getMessage());
        }
        reject();
        reject((MethodHandle[][]) null);
        reject((MethodHandle[]) null);
        reject(new MethodHandle[5]);
        reject(new MethodHandle[]{null, inc});
        reject(new MethodHandle[]{null, inc, inc});
        reject(new MethodHandle[]{null, inc, stop, result}, new MethodHandle[]{null, add, stop, inc});
        reject(new MethodHandle[]{MethodHandles.constant(long.class, 0L), inc, stop});
        reject(new MethodHandle[]{null, add, stop});
    }
}
