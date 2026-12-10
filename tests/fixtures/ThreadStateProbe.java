import java.util.Arrays;

public final class ThreadStateProbe {
    private static final Object MONITOR = new Object();
    private static final Object IDLE = new Object();

    private static void await(Thread thread, Thread.State state) throws Exception {
        for (int attempt = 0; attempt < 3000; attempt++) {
            if (thread.getState() == state) return;
            Thread.sleep(1);
        }
        throw new AssertionError("Expected " + state + ", got " + thread.getState());
    }

    public static void main(String[] args) throws Exception {
        Thread sleeper = new Thread(() -> {
            try {
                Thread.sleep(10000);
            } catch (InterruptedException expected) {
                Thread.currentThread().interrupt();
            }
        });
        Thread waiter = new Thread(() -> {
            synchronized (IDLE) {
                try {
                    IDLE.wait();
                } catch (InterruptedException expected) {
                    return;
                }
            }
        });
        Thread blocker = new Thread(() -> {
            synchronized (MONITOR) {
                // Wait for the main thread to release this monitor.
            }
        });
        Thread joiner = new Thread(() -> {
            try {
                sleeper.join(10000);
            } catch (InterruptedException failure) {
                throw new AssertionError(failure);
            }
        });
        System.out.println("states=" + Arrays.toString(Thread.State.values()));
        System.out.println("enum=" + (Thread.State.valueOf("RUNNABLE") == Thread.currentThread().getState())
            + "/" + Thread.State.WAITING.ordinal() + "/" + Thread.State.class.isEnum());
        System.out.println("initial=" + sleeper.getState());
        synchronized (MONITOR) {
            sleeper.start();
            waiter.start();
            blocker.start();
            joiner.start();
            try {
                await(sleeper, Thread.State.TIMED_WAITING);
                await(waiter, Thread.State.WAITING);
                await(blocker, Thread.State.BLOCKED);
                await(joiner, Thread.State.TIMED_WAITING);
                System.out.println("live=" + sleeper.getState() + "/" + waiter.getState()
                    + "/" + blocker.getState() + "/" + joiner.getState());
            } finally {
                sleeper.interrupt();
                waiter.interrupt();
            }
        }
        sleeper.join();
        waiter.join();
        blocker.join();
        joiner.join();
        System.out.println("finished=" + sleeper.getState() + "/" + waiter.getState()
            + "/" + blocker.getState() + "/" + joiner.getState());
        System.out.println("interrupted=" + sleeper.isInterrupted());
    }
}
