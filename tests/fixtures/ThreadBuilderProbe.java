import java.lang.management.ManagementFactory;
import java.lang.management.ThreadMXBean;
import java.time.Duration;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.ThreadFactory;
import java.util.concurrent.atomic.AtomicReference;

public final class ThreadBuilderProbe {
    public static void main(String[] ignored) throws Exception {
        InheritableThreadLocal<String> parent = new InheritableThreadLocal<>();
        parent.set("inherited");
        Thread.Builder virtual = Thread.ofVirtual();
        boolean sameBuilder = virtual == virtual.name("virtual-", 7)
                .inheritInheritableThreadLocals(false);
        ThreadFactory factory = virtual.factory();
        CountDownLatch ready = new CountDownLatch(1);
        CountDownLatch proceed = new CountDownLatch(1);
        AtomicReference<String> task = new AtomicReference<>();
        AtomicReference<String> exception = new AtomicReference<>();
        Thread.UncaughtExceptionHandler handler =
                (thread, error) -> exception.set(thread.getName() + ":" + error.getMessage());
        virtual.uncaughtExceptionHandler(handler);
        Thread launched = virtual.unstarted(() -> {
            Thread current = Thread.currentThread();
            ThreadMXBean bean = ManagementFactory.getThreadMXBean();
            boolean listed = false;
            for (long id : bean.getAllThreadIds()) listed |= id == current.threadId();
            task.set(current.isVirtual() + ":" + parent.get() + ":" + listed
                    + ":" + (bean.getThreadInfo(current.threadId()) == null));
            ready.countDown();
            try {
                proceed.await();
            } catch (InterruptedException failure) {
                throw new AssertionError(failure);
            }
            throw new IllegalArgumentException("handled");
        });
        launched.setPriority(Thread.MAX_PRIORITY);
        launched.run();
        System.out.println("virtual=" + sameBuilder + ":" + launched.getName() + ":"
                + launched.isVirtual() + ":" + launched.isDaemon() + ":" + launched.getPriority() + ":"
                + launched.getThreadGroup().getName() + ":" + (task.get() == null)
                + ":" + (launched.getUncaughtExceptionHandler() == handler));
        try {
            launched.setDaemon(false);
        } catch (IllegalArgumentException failure) {
            System.out.println("daemon=" + failure.getMessage());
        }
        launched.start();
        ready.await();
        System.out.println("task=" + task.get() + ":" + Thread.getAllStackTraces().containsKey(launched));
        proceed.countDown();
        launched.join();
        System.out.println("finished=" + exception.get() + ":" + launched.getState());
        Thread first = factory.newThread(() -> {});
        Thread second = factory.newThread(() -> {});
        System.out.println("factory=" + first.getName() + ":" + second.getName() + ":" + first.isVirtual());
        try {
            first.join(Duration.ZERO);
        } catch (IllegalThreadStateException error) {
            System.out.println("join-new=" + error.getMessage());
        }

        ThreadGroup group = new ThreadGroup("configured");
        group.setMaxPriority(3);
        Thread platform = Thread.ofPlatform().group(group).name("platform").daemon()
                .priority(8).stackSize(65536).start(() -> task.set(parent.get()));
        platform.join();
        System.out.println("platform=" + platform.getName() + ":" + platform.isVirtual() + ":"
                + platform.isDaemon() + ":" + platform.getPriority() + ":" + task.get());
        Thread direct = Thread.startVirtualThread(() ->
                task.set(Thread.currentThread().getName() + ":" + Thread.currentThread().isVirtual()));
        direct.join();
        System.out.println("direct=" + task.get());
        Thread.currentThread().interrupt();
        Thread.sleep(Duration.ofNanos(-1));
        boolean preserved = Thread.currentThread().isInterrupted();
        try {
            Thread.sleep(Duration.ZERO);
            throw new AssertionError("expected interrupt");
        } catch (InterruptedException expected) {
            System.out.println("duration=" + preserved + ":" + Thread.currentThread().isInterrupted()
                    + ":" + direct.join(Duration.ofNanos(-1)));
        }
        Thread.setDefaultUncaughtExceptionHandler(handler);
        Thread failure = Thread.ofPlatform().name("default-handler").start(() -> {
            throw new IllegalArgumentException("shared");
        });
        System.out.println("default=" + (Thread.getDefaultUncaughtExceptionHandler() == handler) + ":"
                + failure.join(Duration.ofSeconds(2)) + ":" + exception.get());
        Thread.setDefaultUncaughtExceptionHandler(null);
    }
}
