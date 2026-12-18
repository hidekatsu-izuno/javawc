import java.lang.invoke.*;

class LookupRestricted {
    static { System.out.println("unexpected class initialization"); }
    private static int hidden(int x) { return x; }
    public int instance(int x) { return x; }
}

public class MethodHandleLookupProbe {
    public static class Base {
        public String label(String prefix) { return prefix + "base"; }
    }
    public static final class Child extends Base {
        public String label(String prefix) { return prefix + "child"; }
    }
    interface Source<T> { T read(int n); }
    public static class TextSource implements Source<String> {
        public Object read(long n) { return "overload"; }
        public Object other(int n) { return "other"; }
        public String read(int n) { return "bridge-" + n; }
    }
    public static class Parent {
        static { System.out.println("init-parent"); }
        public static int inherited(int n) { return n + 1; }
    }
    public static class Sub extends Parent {
        static { System.out.println("init-sub"); }
    }
    private static int argument() {
        System.out.println("argument");
        return 40;
    }
    private static int via(MethodHandle h, int value) throws Throwable {
        return (int) h.invokeExact(value);
    }
    private static MethodHandle identity(MethodHandle h) { return h; }
    static int fixedHelper() throws Throwable {
        return via(MethodHandles.lookup().findStatic(MethodHandleLookupProbe.class, "twice",
                MethodType.methodType(int.class, int.class)), 7);
    }
    static int escapingHelper() throws Throwable {
        MethodHandle h = MethodHandles.lookup().findStatic(MethodHandleLookupProbe.class, "negate",
                MethodType.methodType(int.class, int.class));
        return via(identity(h), 7);
    }
    private static int combine(MethodHandle first, long value, MethodHandle last) throws Throwable {
        int result = (int) first.invokeExact((int) value);
        return (int) last.invokeExact(result);
    }
    static int partlyFixed(MethodHandle dynamic) throws Throwable {
        MethodHandle fixed = MethodHandles.lookup().findStatic(MethodHandleLookupProbe.class, "negate",
                MethodType.methodType(int.class, int.class));
        return combine(dynamic, 5L, fixed) + combine(fixed, 3L, dynamic);
    }
    private static int overwrite(int value, MethodHandle target, MethodHandle other) throws Throwable {
        if (value < 0) target = other;
        return (int) target.invokeExact(value);
    }
    static int changedHelper(MethodHandle other) throws Throwable {
        MethodHandle fixed = MethodHandles.lookup().findStatic(MethodHandleLookupProbe.class, "negate",
                MethodType.methodType(int.class, int.class));
        return overwrite(-1, fixed, other) + overwrite(4, fixed, other);
    }
    static int usedTwice() throws Throwable {
        MethodHandle h = MethodHandles.lookup().findStatic(MethodHandleLookupProbe.class, "twice",
                MethodType.methodType(int.class, int.class));
        return (int) h.invokeExact(3) + (int) h.invokeExact(4);
    }
    private static int negate(int n) { return -n; }
    static int reassigned(boolean replace) throws Throwable {
        MethodHandle h = MethodHandles.lookup().findStatic(MethodHandleLookupProbe.class, "twice",
                MethodType.methodType(int.class, int.class));
        int first = (int) h.invokeExact(7);
        if (replace) h = MethodHandles.lookup().findStatic(MethodHandleLookupProbe.class, "negate",
                MethodType.methodType(int.class, int.class));
        return first + (int) h.invokeExact(3);
    }
    static MethodHandle escaped() throws Throwable {
        MethodHandle h = MethodHandles.lookup().findStatic(MethodHandleLookupProbe.class, "twice",
                MethodType.methodType(int.class, int.class));
        System.out.println((int) h.invokeExact(5));
        return h;
    }
    static void mixedTypes() throws Throwable {
        MethodHandle h = MethodHandles.lookup().findStatic(MethodHandleLookupProbe.class, "twice",
                MethodType.methodType(int.class, int.class));
        System.out.println((int) h.invokeExact(6));
        System.out.println((long) h.invokeExact(7));
    }
    static int denied() throws Throwable {
        return (int) MethodHandles.lookup().findStatic(LookupRestricted.class, "hidden",
                MethodType.methodType(int.class, int.class)).invokeExact(argument());
    }
    static int wrongKind() throws Throwable {
        return (int) MethodHandles.lookup().findStatic(LookupRestricted.class, "instance",
                MethodType.methodType(int.class, int.class)).invokeExact(argument());
    }
    static int missingTarget() throws Throwable {
        return (int) MethodHandles.lookup().findStatic(MethodHandleLookupProbe.class, "missing",
                MethodType.methodType(int.class, int.class)).invokeExact(argument());
    }
    static long wrongCallType() throws Throwable {
        return (long) MethodHandles.lookup().findStatic(MethodHandleLookupProbe.class, "twice",
                MethodType.methodType(int.class, int.class)).invokeExact(argument());
    }
    private static int twice(int value) { return value * 2; }
    public int instance(int value) { return value; }
    public static void fail() { throw new IllegalStateException("target"); }
    public static void main(String[] args) throws Throwable {
        MethodHandles.Lookup lookup = MethodHandles.lookup();
        Class<?> owner = MethodHandleLookupProbe.class;
        MethodType type = MethodType.methodType(int.class, int.class);
        MethodHandle inherited = lookup.findStatic(Sub.class, "inherited", type);
        System.out.println("resolved");
        System.out.println((int) inherited.invokeExact(argument()));
        MethodHandle twice = lookup.findStatic(owner, "twice", type);
        System.out.println(twice.type() == type);
        System.out.println((int) twice.invokeExact(21));
        System.out.println(twice.invokeWithArguments(17));
        try {
            lookup.findStatic(owner, "instance", type);
        } catch (IllegalAccessException e) { System.out.println("instance"); }
        try {
            lookup.findVirtual(owner, "twice", type);
        } catch (IllegalAccessException e) { System.out.println("static"); }
        try {
            MethodHandles.publicLookup().findStatic(owner, "twice", type);
        } catch (IllegalAccessException e) { System.out.println("private"); }
        try {
            lookup.findStatic(owner, "twice", type.changeReturnType(long.class));
        } catch (NoSuchMethodException e) { System.out.println("return"); }
        System.out.println(fixedHelper());
        System.out.println(escapingHelper());
        System.out.println(via(twice, 12));
        System.out.println(partlyFixed(twice));
        System.out.println(changedHelper(twice));
        System.out.println(usedTwice());
        System.out.println(reassigned(false));
        System.out.println(reassigned(true));
        System.out.println((int) escaped().invokeExact(9));
        try { mixedTypes(); }
        catch (WrongMethodTypeException e) { System.out.println("mixed types"); }
        try { denied(); }
        catch (IllegalAccessException e) { System.out.println("denied before argument"); }
        try { wrongKind(); }
        catch (IllegalAccessException e) { System.out.println("instance before argument"); }
        try { missingTarget(); }
        catch (NoSuchMethodException e) { System.out.println("missing before argument"); }
        try { wrongCallType(); }
        catch (WrongMethodTypeException e) { System.out.println("wrong after argument"); }
        MethodHandle bridge = lookup.findVirtual(TextSource.class, "read",
                MethodType.methodType(Object.class, int.class));
        System.out.println((Object) bridge.invokeExact(new TextSource(), 17));
        MethodHandleInfo info = lookup.revealDirect(bridge);
        System.out.println(info.getMethodType() + ":" + (info.getModifiers() & 0x40));
        System.out.println(MethodHandles.reflectAs(java.lang.reflect.Method.class, bridge).getReturnType());
        System.out.println(info.reflectAs(
                java.lang.reflect.Method.class, lookup).isBridge());
        System.out.println(TextSource.class.getDeclaredMethod("read", int.class).getReturnType());
        try {
            lookup.findVirtual(TextSource.class, "read", MethodType.methodType(CharSequence.class, int.class));
        } catch (NoSuchMethodException e) { System.out.println("exact return"); }
        MethodHandle label = lookup.findVirtual(Base.class, "label",
                MethodType.methodType(String.class, String.class));
        Base child = new Child();
        System.out.println(label.type());
        System.out.println((String) label.invokeExact(child, "call-"));
        System.out.println(label.invokeWithArguments(new Base(), "call-"));
        try {
            lookup.findStatic(owner, "fail", MethodType.methodType(void.class)).invokeExact();
        } catch (IllegalStateException e) { System.out.println(e.getMessage()); }
    }
}
