import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.lang.management.ManagementFactory;
import java.lang.management.MemoryManagerMXBean;
import java.lang.management.MemoryMXBean;
import java.lang.management.MemoryPoolMXBean;
import java.lang.management.MemoryType;
import java.lang.management.MemoryUsage;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import javax.management.ObjectName;

public final class MemoryPoolMXBeanProbe {
    private static final int PAYLOAD_BYTES = 6 * 1024 * 1024;
    private static volatile Object live;

    public static final class Payload {
        public static int answer() {
            return 47;
        }
    }

    private static final class Loader extends ClassLoader {
        Class<?> define(String name, byte[] bytes) {
            return defineClass(name, bytes, 0, bytes.length);
        }
    }

    private static void retained() {
        byte[][] objects = new byte[6][1024 * 1024];
        objects[0][0] = 42;
        live = objects;
    }

    private static boolean wellFormed(MemoryUsage usage) {
        return usage.getInit() >= -1 && usage.getUsed() >= 0 && usage.getUsed() <= usage.getCommitted()
                && (usage.getMax() == -1 || usage.getCommitted() <= usage.getMax());
    }

    private static void reportFailure(String operation, Runnable action) {
        try {
            action.run();
            throw new AssertionError("Unexpected success in " + operation);
        } catch (RuntimeException failure) {
            System.out.println(operation + "|" + failure.getClass().getName() + "|" + failure.getMessage());
        }
    }

    private static void checkType() {
        MemoryType[] types = MemoryType.values();
        for (MemoryType type : types) {
            System.out.println("type|" + type.name() + "|" + type + "|" + type.ordinal()
                    + "|" + (MemoryType.valueOf(type.name()) == type));
        }
        types[0] = null;
        System.out.println("values|" + (MemoryType.values()[0] == MemoryType.HEAP));
        reportFailure("type-null", () -> MemoryType.valueOf(null));
        reportFailure("type-unknown", () -> MemoryType.valueOf("OTHER"));
    }

    private static void checkThresholds(MemoryPoolMXBean usage, MemoryPoolMXBean collection) {
        reportFailure("usage-threshold", () -> usage.getUsageThreshold());
        reportFailure("usage-set", () -> usage.setUsageThreshold(-1));
        reportFailure("usage-exceeded", () -> usage.isUsageThresholdExceeded());
        reportFailure("usage-count", () -> usage.getUsageThresholdCount());
        reportFailure("collection-threshold", () -> collection.getCollectionUsageThreshold());
        reportFailure("collection-set", () -> collection.setCollectionUsageThreshold(-1));
        reportFailure("collection-exceeded", () -> collection.isCollectionUsageThresholdExceeded());
        reportFailure("collection-count", () -> collection.getCollectionUsageThresholdCount());
    }

    private static long heapUsage(List<MemoryPoolMXBean> pools) {
        long used = 0;
        for (MemoryPoolMXBean pool : pools) {
            if (pool.getType() == MemoryType.HEAP) {
                used += pool.getUsage().getUsed();
            }
        }
        return used;
    }

    private static void checkMemory(List<MemoryPoolMXBean> pools) {
        MemoryMXBean manager = ManagementFactory.getMemoryMXBean();
        manager.gc();
        long before = heapUsage(pools);
        retained();
        manager.gc();
        long larger = heapUsage(pools);
        live = null;
        manager.gc();
        long freed = heapUsage(pools);
        boolean collection = false;
        boolean reset = true;
        for (MemoryPoolMXBean pool : pools) {
            pool.resetPeakUsage();
            reset &= wellFormed(pool.getPeakUsage());
            if (pool.getType() == MemoryType.HEAP) {
                MemoryUsage sample = pool.getCollectionUsage();
                collection |= sample != null && wellFormed(sample);
            }
        }
        System.out.println("memory|" + (larger - before > PAYLOAD_BYTES / 2)
                + "|" + (larger - freed > PAYLOAD_BYTES / 2) + "|" + collection + "|" + reset);
    }

    private static void checkBackend(List<MemoryPoolMXBean> pools) throws Exception {
        MemoryPoolMXBean heap = null;
        MemoryPoolMXBean images = null;
        for (MemoryPoolMXBean pool : pools) {
            if (pool.getName().equals("WasmGC Heap")) {
                heap = pool;
            } else if (pool.getName().equals("Wasmtime Module Images")) {
                images = pool;
            }
        }
        if (heap == null || images == null) {
            throw new AssertionError("Missing JavaWC memory pools");
        }
        MemoryMXBean memory = ManagementFactory.getMemoryMXBean();
        memory.gc();
        heap.resetPeakUsage();
        long before = heap.getUsage().getUsed();
        retained();
        live = null;
        memory.gc();
        long peak = heap.getPeakUsage().getUsed();
        MemoryUsage collected = heap.getCollectionUsage();
        heap.resetPeakUsage();
        long reset = heap.getPeakUsage().getUsed();
        System.out.println("backend-heap|" + (peak - before >= PAYLOAD_BYTES)
                + "|" + (peak - collected.getUsed() >= PAYLOAD_BYTES)
                + "|" + (peak - reset >= PAYLOAD_BYTES - 4096)
                + "|" + (collected.getUsed() <= collected.getCommitted()));

        long priorImages = images.getUsage().getUsed();
        String name = "MemoryPoolMXBeanProbe$Payload";
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (InputStream stream = MemoryPoolMXBeanProbe.class.getResourceAsStream("/" + name + ".class")) {
            if (stream == null) {
                throw new AssertionError("Missing dynamic class bytes");
            }
            byte[] block = new byte[256];
            for (int count; (count = stream.read(block)) != -1;) {
                bytes.write(block, 0, count);
            }
        }
        Class<?> defined = new Loader().define(name, bytes.toByteArray());
        int answer = ((Integer) defined.getMethod("answer").invoke(null)).intValue();
        images.resetPeakUsage();
        long now = images.getUsage().getUsed();
        System.out.println("backend-images|" + answer + "|" + (now > priorImages)
                + "|" + (now == images.getPeakUsage().getUsed())
                + "|" + (images.getCollectionUsage() == null)
                + "|" + (now == memory.getNonHeapMemoryUsage().getUsed()));
    }

    public static void main(String[] args) throws Exception {
        checkType();
        List<MemoryPoolMXBean> pools = ManagementFactory.getMemoryPoolMXBeans();
        List<MemoryPoolMXBean> again = ManagementFactory.getMemoryPoolMXBeans();
        Set<String> managers = new HashSet<>();
        for (MemoryManagerMXBean manager : ManagementFactory.getMemoryManagerMXBeans()) {
            managers.add(manager.getName());
        }
        boolean valid = true;
        boolean sameBeans = pools != again && pools.size() == again.size();
        boolean heap = false;
        boolean nonHeap = false;
        MemoryPoolMXBean withoutUsageThreshold = null;
        MemoryPoolMXBean withoutCollectionThreshold = null;
        for (int i = 0; i < pools.size(); i++) {
            MemoryPoolMXBean pool = pools.get(i);
            ObjectName name = pool.getObjectName();
            valid &= pool.isValid() && name.getDomain().equals("java.lang")
                    && name.getKeyProperty("type").equals("MemoryPool")
                    && name.getKeyProperty("name").equals(pool.getName());
            String[] managing = pool.getMemoryManagerNames();
            for (String manager : managing) {
                valid &= managers.contains(manager);
            }
            valid &= managing != pool.getMemoryManagerNames();
            MemoryUsage current = pool.getUsage();
            MemoryUsage peak = pool.getPeakUsage();
            valid &= wellFormed(current) && wellFormed(peak) && peak.getUsed() >= current.getUsed();
            sameBeans &= pool == again.get(i);
            heap |= pool.getType() == MemoryType.HEAP;
            nonHeap |= pool.getType() == MemoryType.NON_HEAP;
            if (!pool.isUsageThresholdSupported()) {
                withoutUsageThreshold = pool;
            }
            if (!pool.isCollectionUsageThresholdSupported()) {
                withoutCollectionThreshold = pool;
            }
        }
        again.clear();
        System.out.println("metadata|" + valid + "|" + sameBeans + "|" + heap + "|" + nonHeap
                + "|" + (!pools.isEmpty() && again.isEmpty()));
        checkThresholds(withoutUsageThreshold, withoutCollectionThreshold);
        reportFailure("singleton", () -> ManagementFactory.getPlatformMXBean(MemoryPoolMXBean.class));
        checkMemory(pools);
        if (args.length != 0) {
            checkBackend(pools);
        }
    }
}
