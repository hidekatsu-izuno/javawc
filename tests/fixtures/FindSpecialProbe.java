import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.util.Map;

public class FindSpecialProbe {
    public interface Root { default int score() { return 31; } }
    public interface Default extends Root { default int score() { return 32; } }
    public interface Abstract { int absent(); }
    public interface ChildMap extends Map<String, String> {
        static void checkStaticMethod() throws IllegalAccessException {
            try {
                MethodHandles.lookup().findSpecial(ChildMap.class, "copyOf",
                        MethodType.methodType(Map.class, Map.class), ChildMap.class);
                throw new AssertionError();
            } catch (NoSuchMethodException expected) {
                System.out.println("no inherited static method");
            }
        }
    }
    public abstract static class ProbeFileSystem extends java.nio.file.FileSystem {
        public int score() { return 7; }

        static MethodHandle find(String name) throws ReflectiveOperationException {
            return MethodHandles.lookup().findSpecial(ProbeFileSystem.class, name,
                    MethodType.methodType(int.class), ProbeFileSystem.class);
        }
    }
    public interface Generic<T> { T item(); }
    public static class Concrete implements Generic<String> {
        public String item() { return "concrete"; }
    }
    public static class Derived extends Concrete {
        public String item() { return "derived"; }
        void checkBridge() throws Throwable {
            // The bridge calls item() virtually, the String method does not.
            MethodHandles.Lookup lookup = MethodHandles.lookup();
            MethodHandle bridge = lookup.findSpecial(Concrete.class, "item",
                    MethodType.methodType(Object.class), Derived.class);
            MethodHandle body = lookup.findSpecial(Concrete.class, "item",
                    MethodType.methodType(String.class), Derived.class);
            System.out.println((Object) bridge.invokeExact(this));
            System.out.println((String) body.invokeExact(this));
        }
    }
    public static class Base {
        public int value() { return 10; }
        public int value(int n) { return n + 1; }
        public static int staticValue() { return 5; }
        public void fail() { throw new IllegalStateException("direct"); }
        public int total(int... numbers) {
            int sum = 0;
            for (int value : numbers) sum += value;
            return sum;
        }
    }
    public static class Parent extends Base {
        public int value() { return 20; }
    }
    public static class Child extends Parent implements Default, Abstract {
        public int value() { return 30; }
        public int score() { return 33; }
        public int absent() { return 1; }
        private int hidden() { return 41; }
        static MethodHandles.Lookup lookup() { return MethodHandles.lookup(); }
    }

    static MethodHandle select(MethodHandles.Lookup lookup, Class<?> owner, MethodType type)
            throws ReflectiveOperationException {
        return lookup.findSpecial(owner, "value", type, Child.class);
    }

    static MethodHandle byName(MethodHandles.Lookup lookup, String name, MethodType type, Class<?> caller)
            throws ReflectiveOperationException {
        return lookup.findSpecial(Base.class, name, type, caller);
    }

    public static void main(String[] args) throws Throwable {
        new Derived().checkBridge();
        ChildMap.checkStaticMethod();
        System.out.println(ProbeFileSystem.find("score").type()
                == MethodType.methodType(int.class, ProbeFileSystem.class));
        Child child = new Child();
        MethodHandles.Lookup lookup = Child.lookup();
        MethodType type = MethodType.methodType(int.class);
        MethodHandle parent = select(lookup, Base.class, type);
        System.out.println(MethodHandles.reflectAs(java.lang.reflect.Method.class, parent).getDeclaringClass().getName());
        System.out.println((int) byName(lookup, "value", type, Child.class).invokeExact(child));
        System.out.println(parent.type() == MethodType.methodType(int.class, Child.class));
        System.out.println((int) parent.invokeExact(child));
        System.out.println((int) select(lookup, Parent.class, type).invokeExact(child));
        System.out.println((int) select(lookup, Child.class, type).invokeExact(child));
        System.out.println((int) select(lookup, Base.class,
                MethodType.methodType(int.class, int.class)).invoke(child, (byte) 6));
        System.out.println((int) lookup.findSpecial(Child.class, "hidden", type,
                Child.class).invokeExact(child));
        System.out.println((int) lookup.findSpecial(Default.class, "score", type,
                Child.class).invokeExact(child));
        MethodHandle total = lookup.findSpecial(Base.class, "total",
                MethodType.methodType(int.class, int[].class), Child.class);
        System.out.println(total.isVarargsCollector());
        System.out.println((int) total.invoke(child, 2, 3, 4));
        try {
            lookup.findSpecial(Base.class, "fail", MethodType.methodType(void.class),
                    Child.class).invokeExact(child);
        } catch (IllegalStateException e) { System.out.println(e.getMessage()); }
        try {
            parent.invoke((Child) null);
        } catch (NullPointerException expected) { System.out.println("null"); }
        try {
            parent.invoke(new Parent());
        } catch (ClassCastException expected) { System.out.println("receiver"); }
        try {
            select(MethodHandles.publicLookup(), Parent.class, type);
        } catch (IllegalAccessException expected) { System.out.println("public"); }
        try {
            select(MethodHandles.lookup(), Parent.class, type);
        } catch (IllegalAccessException expected) { System.out.println("caller"); }
        try {
            MethodHandle score = MethodHandles.lookup().findSpecial(Default.class, "score", type,
                    Child.class);
            System.out.println((int) score.invokeExact(child));
        } catch (IllegalAccessException expected) { System.out.println("interface caller"); }
        try {
            lookup.findSpecial(Root.class, "score", type, Child.class);
        } catch (IllegalAccessException e) { System.out.println(e.getCause().getClass().getName()); }
        try {
            lookup.findSpecial(Abstract.class, "absent", type, Child.class);
        } catch (IllegalAccessException e) { System.out.println(e.getCause().getClass().getName()); }
        try {
            lookup.findSpecial(Base.class, "staticValue", type, Child.class);
        } catch (IllegalAccessException expected) { System.out.println("static"); }
        try {
            select(lookup, Base.class, type.changeReturnType(long.class));
        } catch (NoSuchMethodException expected) { System.out.println("wrong return"); }
        try {
            lookup.findSpecial(Base.class, "unknown", type, Child.class);
        } catch (NoSuchMethodException expected) {
            System.out.println(expected.getCause().getClass().getName());
        }
        try {
            lookup.findSpecial(Base.class, "<init>", MethodType.methodType(void.class), Child.class);
        } catch (NoSuchMethodException expected) {
            System.out.println(expected.getCause() == null);
        }
    }
}
