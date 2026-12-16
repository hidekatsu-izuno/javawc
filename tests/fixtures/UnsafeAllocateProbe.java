import java.lang.reflect.Field;
import sun.misc.Unsafe;

public class UnsafeAllocateProbe {
    private static int initializations;
    private static int constructions;

    static class Parent {
        int first = 19;
        Parent() { constructions++; }
        int get() { return first; }
    }

    static final class Child extends Parent {
        static { initializations++; }
        Object value = "initialized";
        int second = 42;
        private Child(String ignored) { throw new AssertionError("constructor"); }
        @Override int get() { return first + second + 1; }
    }

    static abstract class AbstractTarget {
        static { throwIfInitialized(); }
        private static void throwIfInitialized() { throw new AssertionError("abstract initialized"); }
    }

    static class Broken {
        static int value = fail();
        private static int fail() {
            initializations++;
            throw new IllegalStateException("initialization failed");
        }
    }

    private static void rejected(Unsafe unsafe, Class<?> target) {
        try {
            unsafe.allocateInstance(target);
            throw new AssertionError("allocated " + target);
        } catch (Exception e) {
            System.out.println(e.getClass().getName() + " " + e.getMessage());
        }
    }

    public static void main(String[] args) throws Exception {
        Field field = Unsafe.class.getDeclaredField("theUnsafe");
        field.setAccessible(true);
        Unsafe unsafe = (Unsafe) field.get(null);
        Class<?> type = Child.class;
        System.out.println("before " + initializations);
        Child instance = (Child) unsafe.allocateInstance(type);
        Parent second = (Parent) unsafe.allocateInstance(type);
        System.out.println("after " + initializations + " " + constructions);
        System.out.println("fields " + instance.first + " " + instance.second + " " + instance.value);
        instance.second = 11;
        System.out.println("dispatch " + instance.get() + " " + second.get() + " " + (instance != second));
        System.out.println("object " + (unsafe.allocateInstance(Object.class).getClass() == Object.class));
        rejected(unsafe, Runnable.class);
        rejected(unsafe, AbstractTarget.class);
        rejected(unsafe, int.class);
        rejected(unsafe, void.class);
        rejected(unsafe, Object[].class);
        rejected(unsafe, Class.class);
        try {
            unsafe.allocateInstance(Broken.class);
            throw new AssertionError("first allocation");
        } catch (ExceptionInInitializerError first) {
            System.out.println("first " + first.getCause());
        }
        try {
            unsafe.allocateInstance(Broken.class);
            throw new AssertionError("second allocation");
        } catch (NoClassDefFoundError secondFailure) {
            System.out.println("second " + secondFailure.getClass().getName() + " " + initializations);
        }
    }
}
