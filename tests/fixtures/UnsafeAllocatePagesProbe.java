import java.lang.reflect.Field;
import sun.misc.Unsafe;

// compare-unsafe.sh generates AllocationTargets with abstract classes
// interleaved among concrete subclasses to leave gaps in the dispatch table.
public class UnsafeAllocatePagesProbe {
    static int expected = -1;
    static int initializations;

    static void initialized(int index) {
        if (index != expected) throw new AssertionError("unexpected initializer " + index);
        initializations++;
    }

    static abstract class Base {
        int value = 99;
        Base() { throw new AssertionError("constructor"); }
        abstract int index();
    }

    public static void main(String[] args) throws Exception {
        Field field = Unsafe.class.getDeclaredField("theUnsafe");
        field.setAccessible(true);
        Unsafe unsafe = (Unsafe) field.get(null);
        Class<?>[] targets = AllocationTargets.types;
        int rejected = 0;
        for (int i = targets.length - 1; i >= 0; i--) {
            Class<?> target = targets[i];
            if (i % 7 == 0) {
                try {
                    unsafe.allocateInstance(target);
                    throw new AssertionError("abstract target " + i);
                } catch (InstantiationException ok) {
                    rejected++;
                }
                continue;
            }
            expected = i;
            int before = initializations;
            Base first = (Base) unsafe.allocateInstance(target);
            expected = -1;
            Base second = (Base) unsafe.allocateInstance(target);
            if (first.getClass() != target || second.getClass() != target ||
                    first == second || first.value != 0 || second.value != 0 ||
                    first.index() != i || second.index() != i || initializations != before + 1)
                throw new AssertionError(i);
        }
        System.out.println("initialized " + initializations + " rejected " + rejected);
    }
}
