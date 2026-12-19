import java.util.concurrent.TimeUnit;
import java.util.concurrent.locks.*;

public class LockConditionsProbe {
    static class Small extends AbstractQueuedSynchronizer {
        protected boolean isHeldExclusively() { return getState() != 0; }
        protected boolean tryAcquire(int n) { return compareAndSetState(0,n); }
        protected boolean tryRelease(int n) { setState(0); return true; }
        int state() { return getState(); }
        class Exposed extends ConditionObject {
            void check() {
                System.out.println(hasWaiters()+":"+getWaitQueueLength()+":"+getWaitingThreads().size());
            }
        }
    }
    static class Big extends AbstractQueuedLongSynchronizer {
        protected boolean isHeldExclusively() { return getState() != 0; }
        protected boolean tryAcquire(long n) { return compareAndSetState(0,n); }
        protected boolean tryRelease(long n) { setState(0); return true; }
        long state() { return getState(); }
    }
    static class RW extends ReentrantReadWriteLock {
        int waiting(Condition c) { return getWaitingThreads(c).size(); }
    }
    static String suffix(Object value) {
        String text = value.toString();
        return text.substring(text.indexOf('['));
    }
    public static void main(String[] args) throws Exception {
        RW rw = new RW();
        var writer = rw.writeLock();
        Condition condition = writer.newCondition();
        System.out.println(condition.getClass().getName());
        System.out.println(suffix(writer));
        try { rw.hasWaiters(condition); }
        catch (IllegalMonitorStateException ex) { System.out.println("not held"); }
        writer.lock();
        writer.lock();
        System.out.println(suffix(rw));
        System.out.println(suffix(rw.readLock()));
        System.out.println(suffix(writer));
        Thread notifier = new Thread(() -> {
            writer.lock();
            System.out.println(rw.hasWaiters(condition)+":"+rw.getWaitQueueLength(condition)+":"+rw.waiting(condition));
            condition.signal();
            writer.unlock();
        });
        notifier.start();
        System.out.println(condition.await(10,TimeUnit.SECONDS));
        System.out.println(writer.getHoldCount());
        writer.unlock();
        writer.unlock();
        notifier.join();
        Small small = new Small();
        Small.Exposed first = small.new Exposed();
        System.out.println(small.owns(first));
        System.out.println(new Small().owns(first));
        try { new Small().hasWaiters(first); }
        catch (IllegalArgumentException ex) { System.out.println("foreign"); }
        small.acquire(3);
        first.check();
        System.out.println(first.awaitNanos(0) <= 0);
        System.out.println(small.state());
        first.signalAll();
        small.release(3);
        Big big = new Big();
        var second = big.new ConditionObject();
        System.out.println(big.owns(second));
        try { second.signal(); }
        catch (IllegalMonitorStateException ex) { System.out.println("not held"); }
        long large = 1L << 35;
        big.acquire(large);
        System.out.println(big.hasWaiters(second)+":"+big.getWaitQueueLength(second)+":"+big.getWaitingThreads(second).size());
        System.out.println(second.await(0,TimeUnit.MILLISECONDS));
        System.out.println(big.state());
        big.release(large);
    }
}
