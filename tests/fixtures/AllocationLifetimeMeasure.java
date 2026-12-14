import java.lang.management.GarbageCollectorMXBean;
import java.lang.management.ManagementFactory;
import java.lang.management.MemoryMXBean;
import java.util.List;

// Measure the same loops in isolation, including the cost of the MXBean queries.
public class AllocationLifetimeMeasure {
    static final class Row {
        final int id, amount;
        Row(int id, int amount) { this.id = id; this.amount = amount; }
    }
    static Row last, other;

    static int rows(int count, int mask) {
        int sum = 0;
        for (int i = 0; i < count; ++i) {
            Row r = new Row(i, i + 17);
            sum = 31 * sum + (r.id ^ r.amount);
            if ((i & mask) == mask) {
                if (r == last) throw new AssertionError();
                last = r;
                other = r;
            }
        }
        if (last != other) throw new AssertionError();
        return sum + (last == null ? 0 : last.id);
    }

    static int scratch(int count) {
        int sum = 0;
        for (int i = 0; i < count; ++i) {
            byte[] data = new byte[8192];
            data[0] = (byte)(i * 31);
            sum += data[0] + data[1];
        }
        return sum;
    }

    static long collections(List<GarbageCollectorMXBean> beans) {
        long total = 0;
        for (GarbageCollectorMXBean b : beans) {
            total += Math.max(0, b.getCollectionCount());
        }
        return total;
    }

    public static void main(String[] args) {
        int count = Integer.parseInt(args[0]);
        int mask = Integer.parseInt(args[1]);
        MemoryMXBean memory = ManagementFactory.getMemoryMXBean();
        List<GarbageCollectorMXBean> beans = ManagementFactory.getGarbageCollectorMXBeans();
        collections(beans);
        memory.getHeapMemoryUsage();
        rows(1, 0);
        scratch(1);
        last = other = null;
        System.gc();
        long before = collections(beans);
        long used = memory.getHeapMemoryUsage().getUsed();
        int checksum = mask < 0 ? scratch(count) : rows(count, mask);
        long change = memory.getHeapMemoryUsage().getUsed() - used;
        long gc = collections(beans) - before;
        System.out.println(checksum);
        System.out.println(gc);
        System.out.println(change);
    }
}
