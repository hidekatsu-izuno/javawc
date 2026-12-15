import java.lang.foreign.Arena;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.ValueLayout;
import sun.misc.Unsafe;

@SuppressWarnings("removal")
public class UnsafeForeignProbe {
    public static void main(String[] args) throws Exception {
        var singleton = Unsafe.class.getDeclaredField("theUnsafe");
        singleton.setAccessible(true);
        Unsafe u = (Unsafe) singleton.get(null);
        long address = u.allocateMemory(32);
        try (Arena arena = Arena.ofShared()) {
            var first = MemorySegment.ofAddress(address + 8).reinterpret(16);
            u.putLong(address + 8, 0x1122334455667788L);
            System.out.println(first.get(ValueLayout.JAVA_LONG, 0));
            first.set(ValueLayout.JAVA_INT, 4, 9876);
            System.out.println(u.getInt(address + 12));
            var second = arena.allocate(32, 8);
            second.set(ValueLayout.JAVA_INT, 8, 7123);
            System.out.println(u.getInt(second.address() + 8));
            u.putLong(second.address(), -334455L);
            System.out.println(second.get(ValueLayout.JAVA_LONG, 0));
            u.copyMemory(second.address(), address, 16);
            System.out.println(first.get(ValueLayout.JAVA_INT, 0));
        } finally {
            u.freeMemory(address);
        }
    }
}
