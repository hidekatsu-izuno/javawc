import java.lang.reflect.Field;
import sun.misc.Unsafe;

@SuppressWarnings("removal")
public class UnsafeInitializeProbe {
    static Unsafe u;
    static int count;
    static class Empty {}
    static class Parent {
        static { count++; }
    }
    static class Child extends Parent {
        static {
            System.out.println("during=" + u.shouldBeInitialized(Child.class));
            u.ensureClassInitialized(Child.class);
            count++;
        }
    }
    static class Broken {
        static { if (count > 0) throw new IllegalStateException(); }
    }
    static void check(Class<?> type) {
        System.out.println("before=" + u.shouldBeInitialized(type) + "/" + count);
        for (int i = 0; i < 2; i++) {
            try { u.ensureClassInitialized(type); }
            catch (LinkageError e) { System.out.println(e.getClass().getName()); }
            System.out.println("after=" + u.shouldBeInitialized(type) + "/" + count);
        }
    }
    public static void main(String[] args) throws Exception {
        Field f = Unsafe.class.getDeclaredField("theUnsafe");
        f.setAccessible(true);
        u = (Unsafe) f.get(null);
        check(int.class);
        check(Child[].class);
        check(Empty.class);
        check(Child.class);
        check(Parent.class);
        check(Broken.class);
    }
}
