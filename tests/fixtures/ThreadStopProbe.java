import java.lang.ref.ReferenceQueue;
import java.util.concurrent.locks.LockSupport;

@SuppressWarnings("deprecation")
public final class ThreadStopProbe {
    private static volatile String outcome;
    private static volatile boolean ready;
    private static volatile int spins;

    public static void main(String[] args) throws Exception {
        boolean modern = stop("self", Thread.currentThread());
        Thread stoppedBeforeStart = new Thread(() -> outcome = "ran");
        stoppedBeforeStart.setUncaughtExceptionHandler((thread, error) -> outcome = "handler invoked");
        stop("new", stoppedBeforeStart);
        System.out.println("new state=" + stoppedBeforeStart.getState() + "|" + stoppedBeforeStart.isInterrupted());
        stoppedBeforeStart.start();
        stoppedBeforeStart.join();
        System.out.println("new run=" + outcome + "|" + stoppedBeforeStart.getState());
        stop("terminated", stoppedBeforeStart);
        System.out.println("terminated state=" + stoppedBeforeStart.getState() + "|" + stoppedBeforeStart.isInterrupted());
        if (modern) {
            Thread active = sleeper();
            active.start();
            await(active, Thread.State.TIMED_WAITING);
            stop("active", active);
            System.out.println("active state=" + active.isAlive() + "|" + active.isInterrupted());
            active.interrupt();
            active.join();
            return;
        }

        exerciseMonitor(false);
        exerciseMonitor(true);
        exerciseJoin();
        exercisePark();
        exerciseReferenceQueue();
        exerciseLoop();
        exerciseUncaught();
    }

    private static boolean stop(String label, Thread target) {
        try {
            target.stop();
            System.out.println(label + "=returned");
            return false;
        } catch (ThreadDeath death) {
            System.out.println(label + "=" + death.getClass().getSimpleName() + "|" + death.getMessage());
            return false;
        } catch (UnsupportedOperationException error) {
            System.out.println(label + "=" + error.getClass().getSimpleName() + "|" + error.getMessage());
            return true;
        }
    }

    private static void exerciseMonitor(boolean wait) throws Exception {
        Object monitor = new Object();
        outcome = null;
        Thread target = new Thread(() -> {
            synchronized (monitor) {
                synchronized (monitor) {
                    try {
                        if (wait) {
                            monitor.wait();
                        } else {
                            Thread.sleep(30_000);
                        }
                    } catch (ThreadDeath death) {
                        outcome = "death|" + Thread.holdsLock(monitor) + "|" + Thread.currentThread().isInterrupted();
                    } catch (InterruptedException error) {
                        outcome = "interrupted";
                    }
                }
            }
        });
        target.start();
        await(target, wait ? Thread.State.WAITING : Thread.State.TIMED_WAITING);
        target.stop();
        target.join(3000);
        synchronized (monitor) {
            System.out.println((wait ? "wait=" : "sleep=") + outcome + "|" + target.isAlive());
        }
    }

    private static void exerciseJoin() throws Exception {
        outcome = null;
        Thread sleeping = sleeper();
        Thread joining = new Thread(() -> {
            try {
                sleeping.join();
            } catch (ThreadDeath death) {
                outcome = "death|" + Thread.currentThread().isInterrupted();
            } catch (InterruptedException error) {
                outcome = "interrupted";
            }
        });
        sleeping.start();
        joining.start();
        await(joining, Thread.State.WAITING);
        joining.stop();
        joining.join(3000);
        System.out.println("join=" + outcome + "|" + joining.isAlive() + "|" + sleeping.isAlive());
        sleeping.interrupt();
        sleeping.join();
    }

    private static void exercisePark() throws Exception {
        outcome = null;
        Object blocker = new Object();
        Thread target = new Thread(() -> {
            try {
                do {
                    LockSupport.park(blocker);
                } while (!Thread.currentThread().isInterrupted());
            } catch (ThreadDeath death) {
                outcome = "death|" + Thread.currentThread().isInterrupted();
            }
        });
        target.start();
        await(target, Thread.State.WAITING);
        target.stop();
        target.join(3000);
        System.out.println("park=" + outcome + "|" + (LockSupport.getBlocker(target) == null)
                + "|" + target.isAlive() + "|" + target.isInterrupted());
    }

    private static void exerciseReferenceQueue() throws Exception {
        outcome = null;
        ReferenceQueue<Object> queue = new ReferenceQueue<>();
        Thread target = new Thread(() -> {
            try {
                queue.remove();
            } catch (ThreadDeath death) {
                outcome = "death|" + Thread.currentThread().isInterrupted();
            } catch (InterruptedException error) {
                outcome = "interrupted";
            }
        });
        target.start();
        await(target, Thread.State.WAITING);
        target.stop();
        target.join(3000);
        System.out.println("reference queue=" + outcome + "|" + target.isAlive());
    }

    private static void exerciseLoop() throws Exception {
        outcome = null;
        ready = false;
        Thread target = new Thread(() -> {
            try {
                ready = true;
                while (true) {
                    spins++;
                }
            } catch (ThreadDeath death) {
                outcome = "death|" + Thread.currentThread().isInterrupted();
            }
        });
        target.start();
        while (!ready) {
            Thread.yield();
        }
        target.stop();
        target.join(3000);
        System.out.println("loop=" + outcome + "|" + target.isAlive() + "|" + target.isInterrupted());
    }

    private static void exerciseUncaught() throws Exception {
        outcome = null;
        Thread target = sleeper();
        target.setUncaughtExceptionHandler((thread, error) -> outcome = error.getClass().getSimpleName());
        target.start();
        await(target, Thread.State.TIMED_WAITING);
        target.stop();
        target.join(3000);
        System.out.println("uncaught=" + outcome + "|" + target.isAlive());
    }

    private static Thread sleeper() {
        return new Thread(() -> {
            try {
                Thread.sleep(30_000);
            } catch (InterruptedException expected) {
            }
        });
    }

    private static void await(Thread worker, Thread.State state) {
        long deadline = System.nanoTime() + 3_000_000_000L;
        while (worker.getState() != state) {
            if (System.nanoTime() > deadline) {
                throw new IllegalStateException("worker in " + worker.getState());
            }
            Thread.yield();
        }
    }
}
