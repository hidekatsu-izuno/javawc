import java.lang.ref.Cleaner;
import java.lang.ref.Reference;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;

public class CleanerProbe {
    private static volatile Object automatic;
    private static Thread customWorker;

    private static void failure(Runnable operation) {
        try {
            operation.run();
        } catch (RuntimeException expected) {
            System.out.println(expected.getClass().getSimpleName() + ":" + expected.getMessage());
        }
    }

    public static void main(String[] args) throws Exception {
        Cleaner cleaner = Cleaner.create();
        Cleaner custom = Cleaner.create(task -> customWorker = new Thread(task, "custom-cleaner"));
        failure(() -> Cleaner.create(null));
        failure(() -> cleaner.register(null, () -> {}));
        failure(() -> cleaner.register(new Object(), null));

        Object first = new Object();
        Object second = new Object();
        Object third = new Object();
        AtomicInteger calls = new AtomicInteger();
        Cleaner.Cleanable a = cleaner.register(first, () -> calls.addAndGet(1));
        Cleaner.Cleanable b = cleaner.register(second, () -> {
            calls.addAndGet(2);
            throw new IllegalStateException("cleanup");
        });
        Cleaner.Cleanable c = cleaner.register(third, () -> calls.addAndGet(4));
        System.out.println(a.getClass().getName());
        failure(() -> ((Reference<?>) a).get());
        failure(() -> ((Reference<?>) a).clear());
        failure(() -> ((Reference<?>) a).enqueue());
        failure(() -> ((Reference<?>) a).isEnqueued());
        failure(b::clean);
        b.clean();
        c.clean();
        a.clean();
        a.clean();
        Reference.reachabilityFence(first);
        Reference.reachabilityFence(second);
        Reference.reachabilityFence(third);
        System.out.println("explicit:" + calls.get());

        BlockingQueue<String> events = new LinkedBlockingQueue<>();
        automatic = new Object();
        Cleaner.Cleanable cleaning = custom.register(automatic, () -> {
            Thread worker = Thread.currentThread();
            events.add(worker.getName() + ":" + worker.isDaemon() + ":" + (worker == customWorker));
            throw new IllegalStateException("ignored");
        });
        automatic = null;
        System.gc();
        System.out.println(events.poll(5, TimeUnit.SECONDS));
        cleaning.clean();
        System.out.println("no repeat:" + events.isEmpty());

        automatic = new Object();
        custom.register(automatic, () -> events.add("still running"));
        automatic = null;
        System.gc();
        System.out.println(events.poll(5, TimeUnit.SECONDS));
        automatic = new Object();
        cleaner.register(automatic, () -> {
            Thread worker = Thread.currentThread();
            events.add(worker.getName().startsWith("Cleaner-") + ":" + worker.getPriority() + ":" + worker.isDaemon());
        });
        automatic = null;
        System.gc();
        System.out.println(events.poll(5, TimeUnit.SECONDS));
        Reference.reachabilityFence(cleaner);
        Reference.reachabilityFence(custom);
    }
}
