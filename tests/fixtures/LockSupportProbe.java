import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.locks.LockSupport;

public class LockSupportProbe {
    private static void await(Thread thread, Thread.State state, Object blocker) {
        long limit = System.nanoTime() + 5_000_000_000L;
        while (thread.getState() != state || LockSupport.getBlocker(thread) != blocker) {
            if (!thread.isAlive() || System.nanoTime() > limit) {
                throw new AssertionError("expected " + state + ", got " + thread.getState());
            }
            Thread.yield();
        }
        System.out.println(state + " | blocker observed");
    }

    private static void join(Thread thread) throws InterruptedException {
        thread.join(5000);
        if (thread.isAlive()) {
            throw new AssertionError("thread still parked");
        }
    }

    public static void main(String[] args) throws InterruptedException {
        LockSupport.unpark(null);
        try {
            LockSupport.getBlocker(null);
        } catch (NullPointerException expected) {
            System.out.println("null thread rejected");
        }

        Object blocker = new Object();
        AtomicBoolean ready = new AtomicBoolean(false);
        Thread parked = new Thread(() -> {
            Thread self = Thread.currentThread();
            LockSupport.unpark(self);
            LockSupport.unpark(self);
            LockSupport.parkNanos(0);
            LockSupport.park();
            System.out.println("permit consumed");
            while (!ready.get()) {
                LockSupport.park(blocker);
            }
            System.out.println("unparked | " + (LockSupport.getBlocker(self) == null));
        });
        parked.start();
        await(parked, Thread.State.WAITING, blocker);
        ready.set(true);
        LockSupport.unpark(parked);
        join(parked);
        System.out.println("terminated | " + (LockSupport.getBlocker(parked) == null));

        Thread timed = new Thread(() -> {
            LockSupport.parkNanos(blocker, 30_000_000_000L);
            System.out.println("interrupted | " + Thread.currentThread().isInterrupted()
                    + " | " + Thread.interrupted() + " | " + Thread.interrupted());
        });
        timed.start();
        await(timed, Thread.State.TIMED_WAITING, blocker);
        timed.interrupt();
        join(timed);

        Thread absolute = new Thread(() -> {
            LockSupport.parkUntil(blocker, System.currentTimeMillis() + 30_000);
            System.out.println("absolute wake | " + LockSupport.getBlocker(Thread.currentThread()));
        });
        absolute.start();
        await(absolute, Thread.State.TIMED_WAITING, blocker);
        LockSupport.unpark(absolute);
        join(absolute);

        LockSupport.parkUntil(System.currentTimeMillis() - 100);
        LockSupport.parkNanos(-10);
        LockSupport.parkNanos(2_000_000);
        System.out.println("timeouts returned");
    }
}
