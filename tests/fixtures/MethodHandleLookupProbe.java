import java.lang.invoke.*;

public class MethodHandleLookupProbe {
    public static class Base {
        public String label(String prefix) { return prefix + "base"; }
    }
    public static final class Child extends Base {
        public String label(String prefix) { return prefix + "child"; }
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
