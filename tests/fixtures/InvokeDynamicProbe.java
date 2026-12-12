import java.lang.invoke.*;

// Replaced by WriteInvokeDynamicSites before the JAR is assembled.
class DynamicSites {
    static int first(int i) { throw new AssertionError(); }
    static int second(int i) { throw new AssertionError(); }
    static String describe(long i) { throw new AssertionError(); }
    static int change(int i) { throw new AssertionError(); }
    static int fail(int i) { throw new AssertionError(); }
    static int wrong(int i) { throw new AssertionError(); }
}

public class InvokeDynamicProbe {
    static int links;
    static MutableCallSite mutable;
    static int twice(int value) { return value * 2; }
    static int triple(int value) { return value * 3; }

    static String describe(long n) {
        if (n < 0) throw new IllegalStateException("target failure");
        return "value=" + n;
    }

    public static Object collect(MethodHandles.Lookup caller, String name, MethodType type,
                                 Object... args) {
        links++;
        System.out.println(name + "/" + args[0] + "/" + type.equals(args[1]));
        return new ConstantCallSite((MethodHandle) args[2]);
    }

    public static CallSite bootstrap(MethodHandles.Lookup caller, String name, MethodType type,
                                     MethodHandle target, int extra) throws Throwable {
        System.out.println(caller.lookupClass().getName() + "/" + name + "/" + extra);
        links++;
        if (name.equals("fail")) throw new IllegalArgumentException("broken");
        if (name.equals("wrong")) return new ConstantCallSite(MethodHandles.constant(String.class, "x"));
        if (name.equals("change")) {
            mutable = new MutableCallSite(type);
            mutable.setTarget(target);
            return mutable;
        }
        return new ConstantCallSite(target);
    }

    public static void main(String[] args) throws Throwable {
        for (int n = 1; n <= 2; n++) {
            System.out.println(DynamicSites.first(n));
            System.out.println(DynamicSites.second(n + 4));
        }
        System.out.println(DynamicSites.change(5));
        MethodHandle invoker = mutable.dynamicInvoker();
        System.out.println((int) invoker.invokeExact(6));
        MethodHandle triple = MethodHandles.lookup().findStatic(InvokeDynamicProbe.class,
                "triple", mutable.type());
        mutable.setTarget(triple);
        MutableCallSite.syncAll(new MutableCallSite[] {mutable});
        System.out.println(DynamicSites.change(5));
        System.out.println((int) invoker.invokeExact(6));
        VolatileCallSite site = new VolatileCallSite(triple.type());
        MethodHandle live = site.dynamicInvoker();
        try {
            System.out.println((int) live.invokeExact(7));
        } catch (IllegalStateException expected) {
            System.out.println("uninitialized");
        }
        site.setTarget(triple);
        System.out.println((int) live.invokeExact(7));
        try {
            site.setTarget(MethodHandles.constant(String.class, "wrong"));
        } catch (WrongMethodTypeException expected) {
            System.out.println("mismatch");
        }
        for (int n = 0; n < 2; n++) {
            try {
                System.out.println(DynamicSites.fail(n));
            } catch (BootstrapMethodError expected) {
                System.out.println("failure");
            }
            try {
                System.out.println(DynamicSites.wrong(n));
            } catch (BootstrapMethodError expected) {
                System.out.println("wrong type");
            }
        }
        try {
            DynamicSites.describe(-1L);
        } catch (IllegalStateException expected) {
            System.out.println(expected.getMessage());
        }
        System.out.println(DynamicSites.describe(5000000000L));
        System.out.println(links);
    }
}
