import java.lang.ref.PhantomReference;
import java.lang.ref.Reference;
import java.lang.ref.ReferenceQueue;
import java.lang.ref.WeakReference;
import java.util.Arrays;

public class ReferenceQueueWaitProbe {
    private static volatile Object referent;

    private static void expectWaiting(Thread thread, Thread.State expected) throws Exception {
        long end = System.nanoTime() + 2_000_000_000L;
        while (thread.getState() != expected && System.nanoTime() < end) {
            Thread.sleep(1);
        }
        if (thread.getState() != expected) {
            throw new AssertionError(thread.getState());
        }
    }

    public static void main(String[] args) throws Exception {
        ReferenceQueue<Object> queue = new ReferenceQueue<>();
        try {
            queue.remove(-1);
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getClass().getSimpleName() + ":" + expected.getMessage());
        }
        System.out.println("empty:" + (queue.remove(10) == null));
        Thread.currentThread().interrupt();
        try {
            queue.remove();
        } catch (InterruptedException expected) {
            System.out.println("interrupted:" + Thread.currentThread().isInterrupted());
        }
        referent = new Object();
        Reference<Object> weak = new WeakReference<>(referent, queue);
        weak.enqueue();
        Thread.currentThread().interrupt();
        System.out.println("already queued:" + (queue.remove(200) == weak) + ":" + Thread.interrupted());
        System.out.println("removed:" + weak.isEnqueued() + ":" + (queue.poll() == null));

        Reference<Object> manual = new PhantomReference<>(referent, queue);
        Thread producer = new Thread(() -> {
            try {
                expectWaiting(main, Thread.State.WAITING);
                manual.enqueue();
            } catch (Exception failure) {
                throw new AssertionError(failure);
            }
        });
        main = Thread.currentThread();
        producer.start();
        System.out.println("manual:" + (queue.remove(0) == manual));
        producer.join();

        Reference<Object> phantom = new PhantomReference<>(referent, queue);
        Thread collector = new Thread(() -> {
            try {
                expectWaiting(main, Thread.State.TIMED_WAITING);
                referent = null;
                System.gc();
            } catch (Exception failure) {
                throw new AssertionError(failure);
            }
        });
        collector.start();
        System.out.println("collected:" + (queue.remove(5_000) == phantom));
        collector.join();
        System.out.println(ReferenceQueue.class.getMethod("remove", long.class).getGenericReturnType().getTypeName());
        System.out.println(Arrays.toString(ReferenceQueue.class.getMethod("remove").getExceptionTypes()));
    }

    private static Thread main;
}
