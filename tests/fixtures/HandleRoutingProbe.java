import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import static java.lang.invoke.MethodHandles.*;
import static java.lang.invoke.MethodType.methodType;

public class HandleRoutingProbe {
    static int tests, calls;
    public static int pair(int left, int right) { calls++; return left * 10 + right; }
    public static boolean positive(int x) {
        tests++;
        if (x == 0) throw new IllegalStateException();
        return x > 0;
    }
    public static int size(int... values) { return values.length; }
    public static String choose(String a, String b) { return a == null ? b : a; }
    static void invalid(MethodHandle target, MethodType type, int... order) {
        try {
            permuteArguments(target, type, order);
            System.out.println("accepted");
        } catch (IllegalArgumentException | NullPointerException e) {
            System.out.println(e.getClass().getName());
        }
    }
    static void badGuard(MethodHandle predicate, MethodHandle yes, MethodHandle no) {
        try {
            guardWithTest(predicate, yes, no);
            System.out.println("accepted");
        } catch (IllegalArgumentException | NullPointerException e) {
            System.out.println(e.getClass().getName());
        }
    }
    public static void main(String[] args) throws Throwable {
        MethodHandles.Lookup lookup = MethodHandles.lookup();
        MethodType pairType = methodType(int.class, int.class, int.class);
        MethodHandle pair = lookup.findStatic(HandleRoutingProbe.class, "pair", pairType);
        int[] order = {1, 0};
        MethodHandle reverse = permuteArguments(pair, pairType, order);
        order[0] = -1;
        System.out.println((int) reverse.invokeExact(4, 2));
        MethodHandle twice = permuteArguments(pair, methodType(int.class, long.class, int.class), 1, 1);
        System.out.println((int) twice.invokeExact(42L, 6));
        MethodHandle choose = lookup.findStatic(HandleRoutingProbe.class, "choose",
                methodType(String.class, String.class, String.class));
        MethodHandle swap = permuteArguments(choose, choose.type(), 1, 0);
        System.out.println((String) swap.invokeExact("kept", (String) null));
        MethodHandle size = lookup.findStatic(HandleRoutingProbe.class, "size",
                methodType(int.class, int[].class));
        MethodHandle same = permuteArguments(size, size.type(), 0);
        System.out.println(same.isVarargsCollector());
        System.out.println((int) same.invokeExact(new int[] {1, 2, 3}));
        MethodHandle fixed = constant(int.class, 31);
        MethodHandle ignore = permuteArguments(fixed, pairType);
        System.out.println((int) ignore.invokeExact(2, 3));
        MethodHandle positive = lookup.findStatic(HandleRoutingProbe.class, "positive",
                methodType(boolean.class, int.class));
        MethodHandle guard = guardWithTest(positive, reverse, pair);
        System.out.println((int) guard.invokeExact(3, 4));
        System.out.println((int) guard.invokeExact(-1, 9));
        try {
            System.out.println((int) guard.invokeExact(0, 9));
        } catch (IllegalStateException expected) {
            System.out.println("predicate threw");
        }
        MethodHandle nested = insertArguments(permuteArguments(guard, pairType, 1, 0), 0, 4);
        System.out.println((int) nested.invokeExact(5));
        MethodHandle never = constant(boolean.class, false);
        System.out.println((int) guardWithTest(never, pair, ignore).invokeExact(9, 3));
        System.out.println((int) guardWithTest(never, fixed, constant(int.class, 7)).invokeExact());
        System.out.println((int) guardWithTest(guardWithTest(never, positive, positive),
                pair, reverse).invokeExact(1, 2));
        invalid(pair, pairType, -1, 0);
        invalid(pair, pairType, 0, 2);
        invalid(pair, pairType, 0);
        invalid(pair, pairType, (int[]) null);
        invalid(pair, pairType.changeReturnType(long.class), 0, 1);
        invalid(pair, pairType.changeParameterType(0, byte.class), 0, 1);
        badGuard(positive, pair, fixed);
        badGuard(pair, pair, pair);
        badGuard(positive, fixed, fixed);
        badGuard(positive, choose, choose);
        badGuard(null, pair, pair);
        System.out.println(tests);
        System.out.println(calls);
    }
}
