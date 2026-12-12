import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;

public class BindHandleProbe {
    private int base = 10;
    public int sum(String prefix, int... values) {
        int result = base + prefix.length();
        for (int value : values) result += value;
        return result;
    }
    public static long combine(int first, long second, String word, int last) {
        return first * 1000 + second * 100 + word.length() * 10 + last;
    }
    private int increment(int value) { return base + value; }
    public static void main(String[] args) throws Throwable {
        MethodHandles.Lookup lookup = MethodHandles.lookup();
        BindHandleProbe target = new BindHandleProbe();
        MethodType type = MethodType.methodType(int.class, String.class, int[].class);
        MethodHandle sum = lookup.findVirtual(BindHandleProbe.class, "sum", type);
        MethodHandle bound = sum.bindTo(target);
        System.out.println(bound.type() == type);
        System.out.println(bound.isVarargsCollector());
        System.out.println((int) bound.invokeExact("abc", new int[]{1,2}));
        MethodHandle named = lookup.bind(target, "sum", type);
        System.out.println(named.isVarargsCollector());
        System.out.println((int) named.invoke("a", 3, 5, 8));
        MethodHandle increment = lookup.bind(target, "increment",
                MethodType.methodType(int.class, int.class));
        target.base = 20;
        System.out.println((int) increment.invokeExact(6));
        MethodHandle combine = lookup.findStatic(BindHandleProbe.class, "combine",
                MethodType.methodType(long.class, int.class, long.class, String.class, int.class));
        Object[] values = {2, "abc"};
        MethodHandle middle = MethodHandles.insertArguments(combine, 1, values);
        values[0] = 77;
        values[1] = "changed";
        System.out.println((long) middle.invokeExact(1,4));
        MethodHandle last = MethodHandles.insertArguments(middle, 1, (byte) 7);
        System.out.println((long) last.invokeExact(2));
        MethodHandle all = MethodHandles.insertArguments(last, 0, 9);
        System.out.println((long) all.invokeExact());
        System.out.println(all.invokeWithArguments((Object[]) null));
        System.out.println(MethodHandles.insertArguments(middle, 2) == middle);
        MethodHandle nothing = MethodHandles.identity(String.class).bindTo(null);
        System.out.println((String) nothing.invokeExact() == null);
        MethodHandle getter = lookup.findGetter(BindHandleProbe.class, "base", int.class);
        System.out.println((int) getter.bindTo(target).invokeExact());
        try {
            sum.bindTo("bad");
        } catch (ClassCastException expected) { System.out.println("wrong receiver"); }
        try {
            combine.bindTo(3);
        } catch (IllegalArgumentException expected) { System.out.println("primitive"); }
        try {
            all.bindTo("bad");
        } catch (IllegalArgumentException expected) { System.out.println("empty"); }
        try {
            MethodHandles.insertArguments(middle, -1, 4);
        } catch (IllegalArgumentException expected) { System.out.println("negative"); }
        try {
            MethodHandles.insertArguments(middle, 1, 2, 3);
        } catch (IllegalArgumentException expected) { System.out.println("past end"); }
        try {
            MethodHandles.insertArguments(middle, 0, 5L);
        } catch (ClassCastException expected) { System.out.println("narrow"); }
        try {
            MethodHandles.insertArguments(middle, 0, (Object) null);
        } catch (NullPointerException expected) { System.out.println("null"); }
        try {
            MethodHandles.publicLookup().bind(target, "increment",
                    MethodType.methodType(int.class, int.class));
        } catch (IllegalAccessException expected) { System.out.println("private"); }
    }
}
