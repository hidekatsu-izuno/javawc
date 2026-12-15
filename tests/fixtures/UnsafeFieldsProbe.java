import java.lang.reflect.Field;
import sun.misc.Unsafe;

@SuppressWarnings({"deprecation", "removal"})
public class UnsafeFieldsProbe {
    private static class Parent {
        private volatile int number = 23;
        private long large = 0x123456789L;
        private Object reference = "original";
        private boolean flag = true;
        private byte small = -33;
        private short medium = -3333;
        private char letter = '\uffff';
        private float ratio = 1.25f;
        private double fraction = 3.125;
    }

    private static final class Child extends Parent {
        private int number = 81;
        private static volatile int shared = 23;
        private static long total = 0x123456789L;
        private static Object link = "original";
    }

    private static void check(boolean condition, String operation) {
        if (!condition) throw new AssertionError(operation);
    }

    private static long instanceOffset(Unsafe u, String name) throws Exception {
        Field f = Parent.class.getDeclaredField(name);
        long result = u.objectFieldOffset(f);
        check(result != Unsafe.INVALID_FIELD_OFFSET, name);
        check(result == u.objectFieldOffset(Parent.class.getDeclaredField(name)), name);
        check(!f.isAccessible(), name);
        return result;
    }

    private static long staticOffset(Unsafe u, Object base, String name) throws Exception {
        Field f = Child.class.getDeclaredField(name);
        long result = u.staticFieldOffset(f);
        check(result != Unsafe.INVALID_FIELD_OFFSET, name);
        check(result == u.staticFieldOffset(Child.class.getDeclaredField(name)), name);
        check(base == u.staticFieldBase(f), name);
        check(!f.isAccessible(), name);
        return result;
    }

    private static void update(Unsafe u, Object target, long number, long large, long reference) {
        check(u.getInt(target, number) == 23, "int initial");
        u.putOrderedInt(target, number, -10);
        check(u.getIntVolatile(target, number) == -10, "int ordered");
        check(!u.compareAndSwapInt(target, number, 23, 0), "int CAS miss");
        check(u.compareAndSwapInt(target, number, -10, 25), "int CAS hit");
        check(u.getAndAddInt(target, number, 2) == 25, "int add");
        check(u.getAndSetInt(target, number, 31) == 27, "int swap");

        check(u.getLongVolatile(target, large) == 0x123456789L, "long initial");
        u.putLongVolatile(target, large, -3L);
        check(!u.compareAndSwapLong(target, large, 3L, 0L), "long CAS miss");
        check(u.compareAndSwapLong(target, large, -3L, 50L), "long CAS hit");
        check(u.getAndAddLong(target, large, 0x100000000L) == 50L, "long add");
        check(u.getAndSetLong(target, large, -8L) == 0x100000032L, "long swap");

        check(u.getObject(target, reference) == "original", "reference initial");
        Object first = new String("value");
        Object equal = new String("value");
        u.putObject(target, reference, first);
        check(!u.compareAndSwapObject(target, reference, equal, null), "reference identity");
        check(u.compareAndSwapObject(target, reference, first, null), "reference CAS");
        check(u.getAndSetObject(target, reference, "done") == null, "reference swap");
    }

    private static void primitives(Unsafe u, Parent target) throws Exception {
        long flag = instanceOffset(u, "flag");
        long small = instanceOffset(u, "small");
        long medium = instanceOffset(u, "medium");
        long letter = instanceOffset(u, "letter");
        long ratio = instanceOffset(u, "ratio");
        long fraction = instanceOffset(u, "fraction");
        check(u.getBoolean(target, flag) && u.getByte(target, small) == -33, "boolean and byte");
        check(u.getShort(target, medium) == -3333 && u.getChar(target, letter) == 65535, "short and char");
        check(u.getFloat(target, ratio) == 1.25f && u.getDouble(target, fraction) == 3.125, "float and double");
        u.putBoolean(target, flag, false);
        u.putByte(target, small, (byte) -91);
        u.putShort(target, medium, (short) -30000);
        u.putChar(target, letter, '\ufe00');
        u.putFloat(target, ratio, -1.5f);
        u.putDouble(target, fraction, -2.25);
        check(!target.flag && target.small == -91 && target.medium == -30000, "small values");
        check(target.letter == '\ufe00' && target.ratio == -1.5f && target.fraction == -2.25, "other values");
    }

    private static void rejectMismatches(Unsafe u) throws Exception {
        Field instance = Parent.class.getDeclaredField("number");
        Field shared = Child.class.getDeclaredField("shared");
        try {
            u.objectFieldOffset(shared);
            throw new AssertionError("static field accepted");
        } catch (IllegalArgumentException expected) {}
        try {
            u.staticFieldOffset(instance);
            throw new AssertionError("instance field accepted for offset");
        } catch (IllegalArgumentException expected) {}
        try {
            u.staticFieldBase(instance);
            throw new AssertionError("instance field accepted for base");
        } catch (IllegalArgumentException expected) {}
        check(!instance.isAccessible() && !shared.isAccessible(), "mismatch access");
    }

    public static void main(String[] args) throws Exception {
        Field singleton = Unsafe.class.getDeclaredField("theUnsafe");
        singleton.setAccessible(true);
        Unsafe u = (Unsafe) singleton.get(null);
        Child child = new Child();
        Parent target = child;
        Parent other = new Parent();
        long number = instanceOffset(u, "number");
        long hidden = u.objectFieldOffset(Child.class.getDeclaredField("number"));
        check(hidden != number && u.getInt(child, hidden) == 81, "hidden field");
        update(u, target, number, instanceOffset(u, "large"), instanceOffset(u, "reference"));
        primitives(u, target);
        check(target.number == 31 && target.large == -8L && target.reference == "done", "instance writes");
        check(child.number == 81 && other.number == 23, "instance isolation");
        System.out.println("inherited private fields passed");

        Field shared = Child.class.getDeclaredField("shared");
        Object base = u.staticFieldBase(shared);
        check(base == Child.class && !shared.isAccessible(), "static base");
        update(u, base, staticOffset(u, base, "shared"), staticOffset(u, base, "total"),
                staticOffset(u, base, "link"));
        check(Child.shared == 31 && Child.total == -8L && Child.link == "done", "static writes");
        System.out.println("static fields passed");
        rejectMismatches(u);
        System.out.println("mismatches rejected");
    }
}
