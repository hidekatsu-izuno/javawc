import java.util.*;
import java.util.concurrent.*;

@SuppressWarnings("deprecation")
public class UtilServicesProbe {
    static final class Wide extends java.util.concurrent.locks.AbstractQueuedLongSynchronizer {
        protected boolean tryAcquire(long value) { return compareAndSetState(0L, value); }
        protected boolean tryRelease(long value) { return compareAndSetState(value, 0L); }
        protected long tryAcquireShared(long value) { return getState() - value; }
        protected boolean tryReleaseShared(long value) { setState(value); return true; }
        long read() { return getState(); }
    }

    static class Events extends Observable {
        void publish() { setChanged(); notifyObservers(42); }
    }
    public static void main(String[] args) throws Exception {
        Wide wide = new Wide();
        long high = 1L << 42;
        wide.acquire(high);
        System.out.println(wide.read());
        System.out.println(wide.tryAcquireNanos(1L, 0L));
        System.out.println(wide.release(high));
        System.out.println(wide.tryAcquireSharedNanos(high, 0L));
        System.out.println(wide.releaseShared(high));
        wide.acquireSharedInterruptibly(high);
        System.out.println(wide.getQueueLength());
        System.out.println(wide.toString().endsWith("[State = 4398046511104, empty queue]"));
        Events events = new Events();
        Observer original = (source, arg) -> System.out.println("first " + arg);
        events.addObserver(original);
        events.addObserver(original);
        events.addObserver((source, arg) -> {
            System.out.println("second " + source.hasChanged());
            source.deleteObserver(original);
        });
        System.out.println(events.countObservers());
        events.notifyObservers();
        events.publish();
        events.publish();
        events.deleteObservers();
        System.out.println(events.countObservers());
        try { events.addObserver(null); }
        catch (NullPointerException expected) { System.out.println("null observer"); }
        ArrayList<Runnable> tasks = new ArrayList<>();
        CompletionService<String> service = new ExecutorCompletionService<>(tasks::add);
        Future<String> first = service.submit(() -> "a");
        Future<String> second = service.submit(() -> {}, "b");
        System.out.println(service.poll() == null);
        tasks.get(1).run();
        System.out.println(service.take() == second);
        System.out.println(second.get());
        tasks.get(0).run();
        System.out.println(service.poll(1, TimeUnit.SECONDS) == first);
        System.out.println(first.get());
        BlockingQueue<Future<String>> queue = new LinkedBlockingQueue<>();
        CompletionService<String> custom = new ExecutorCompletionService<>(Runnable::run, queue);
        Future<String> failed = custom.submit(() -> { throw new IllegalStateException(); });
        System.out.println(queue.peek() == failed);
        try { custom.take().get(); }
        catch (ExecutionException ex) { System.out.println(ex.getCause().getClass().getName()); }
        System.out.println(BlockingQueue.class.isAssignableFrom(TransferQueue.class));
    }
}
