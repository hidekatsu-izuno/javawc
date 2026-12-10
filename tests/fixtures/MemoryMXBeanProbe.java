import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.lang.management.ManagementFactory;
import java.lang.management.MemoryMXBean;
import java.lang.management.MemoryUsage;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;

public final class MemoryMXBeanProbe {
    private static volatile Object live;
    private static final CountDownLatch FINALIZER_RUNNING = new CountDownLatch(1);
    private static final CountDownLatch RELEASE_FINALIZER = new CountDownLatch(1);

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

    private static final class Finalizable {
        @Override
        protected void finalize() throws InterruptedException {
            FINALIZER_RUNNING.countDown();
            RELEASE_FINALIZER.await();
        }
    }

    private static boolean wellFormed(MemoryUsage data) {
        return data.getInit() >= -1 && data.getUsed() >= 0 && data.getUsed() <= data.getCommitted()
                && (data.getMax() == -1 || data.getCommitted() <= data.getMax());
    }

    private static void check(long init, long used, long committed, long max) {
        try {
            MemoryUsage data = new MemoryUsage(init, used, committed, max);
            System.out.println("probe|value|" + data.getInit() + "|" + data.getUsed() + "|"
                    + data.getCommitted() + "|" + data.getMax() + "|" + data);
        } catch (IllegalArgumentException failure) {
            System.out.println("probe|invalid|" + failure.getMessage());
        }
    }

    private static void createFinalizables() {
        Object[] awaiting = new Object[8];
        for (int i = 0; i < awaiting.length; i++) {
            awaiting[i] = new Finalizable();
        }
        live = awaiting;
    }

    private static void checkPending(MemoryMXBean bean) throws Exception {
        createFinalizables();
        live = null;
        bean.gc();
        try {
            if (!FINALIZER_RUNNING.await(3, TimeUnit.SECONDS)) {
                throw new AssertionError("A finalizer did not start");
            }
            System.out.println("probe|pending|" + (bean.getObjectPendingFinalizationCount() > 0));
        } finally {
            RELEASE_FINALIZER.countDown();
        }
    }

    private static void checkNativeImages(MemoryMXBean bean) throws Exception {
        String name = "MemoryMXBeanProbe$Payload";
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (InputStream stream = MemoryMXBeanProbe.class.getResourceAsStream("/" + name + ".class")) {
            if (stream == null) {
                throw new AssertionError("Missing class payload");
            }
            byte[] block = new byte[256];
            for (int count; (count = stream.read(block)) != -1;) {
                bytes.write(block, 0, count);
            }
        }
        long before = bean.getNonHeapMemoryUsage().getUsed();
        Class<?> defined = new Loader().define(name, bytes.toByteArray());
        int answer = ((Integer) defined.getMethod("answer").invoke(null)).intValue();
        long after = bean.getNonHeapMemoryUsage().getUsed();
        System.out.println("images|" + answer + "|" + (before > 0) + "|" + (after > before));
    }

    public static void main(String[] args) throws Exception {
        MemoryMXBean bean = ManagementFactory.getMemoryMXBean();
        System.out.println("probe|bean|" + bean.getObjectName().getCanonicalName() + "|"
                + (bean == ManagementFactory.getMemoryMXBean()) + "|"
                + (bean == ManagementFactory.getPlatformMXBean(MemoryMXBean.class)) + "|" + bean.isVerbose());

        check(-2, -3, -4, -5);
        check(-1, -3, -4, -5);
        check(-1, -3, -4, -1);
        check(-1, 0, -4, -1);
        check(-1, 100, 99, 2);
        check(-1, 2, 99, 3);
        check(-1, 1024, 2049, -1);
        check(1, 0, 0, 0);
        check(Long.MAX_VALUE, Long.MAX_VALUE, Long.MAX_VALUE, Long.MAX_VALUE);

        bean.gc();
        MemoryUsage before = bean.getHeapMemoryUsage();
        byte[][] retained = new byte[4][1024 * 1024];
        retained[0][2] = 7;
        live = retained;
        bean.gc();
        MemoryUsage larger = bean.getHeapMemoryUsage();
        MemoryUsage nonHeap = bean.getNonHeapMemoryUsage();
        System.out.println("probe|sample|" + wellFormed(before) + "|" + wellFormed(larger) + "|"
                + wellFormed(nonHeap) + "|" + (larger.getUsed() > before.getUsed()) + "|"
                + (nonHeap.getUsed() > 0) + "|" + bean.getObjectPendingFinalizationCount());
        live = null;
        retained = null;
        bean.setVerbose(true);
        System.out.println("probe|verbose|" + bean.isVerbose());
        bean.gc();
        System.gc();
        bean.setVerbose(false);
        MemoryUsage freed = bean.getHeapMemoryUsage();
        System.out.println("probe|released|" + bean.isVerbose() + "|" + (freed.getUsed() < larger.getUsed())
                + "|" + (larger.getUsed() > before.getUsed()));
        checkPending(bean);
        if (args.length != 0) {
            checkNativeImages(bean);
        }
    }
}
