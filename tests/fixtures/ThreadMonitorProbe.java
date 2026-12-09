public class ThreadMonitorProbe {
    private static final Object LOCK = new Object();
    private static volatile boolean entered;
    private static boolean proceed;

    private static void waitForEntry() {
        while (!entered) {
            Thread.yield();
        }
    }

    public static void main(String[] args) throws Exception {
        Thread worker = new Thread(() -> {
            try {
                synchronized (LOCK) {
                    synchronized (LOCK) {
                        entered = true;
                        while (!proceed) {
                            LOCK.wait();
                        }
                        System.out.println(Thread.holdsLock(LOCK));
                    }
                    System.out.println(Thread.holdsLock(LOCK));
                }
                System.out.println(!Thread.holdsLock(LOCK));
            } catch (InterruptedException unexpected) {
                throw new AssertionError(unexpected);
            }
        });
        worker.start();
        waitForEntry();
        synchronized (LOCK) {
            proceed = true;
            LOCK.notify();
        }
        worker.join();

        entered = false;
        Thread interrupted = new Thread(() -> {
            synchronized (LOCK) {
                entered = true;
                try {
                    LOCK.wait();
                } catch (InterruptedException expected) {
                    System.out.println(Thread.holdsLock(LOCK));
                    System.out.println(!Thread.currentThread().isInterrupted());
                }
            }
        });
        interrupted.start();
        waitForEntry();
        synchronized (LOCK) {
            interrupted.interrupt();
        }
        interrupted.join();

        synchronized (LOCK) {
            LOCK.wait(1, 1);
            System.out.println(Thread.holdsLock(LOCK));
            try {
                LOCK.wait(-1);
            } catch (IllegalArgumentException expected) {
                System.out.println("negative timeout rejected");
            }
            Thread.currentThread().interrupt();
            try {
                LOCK.wait();
            } catch (InterruptedException expected) {
                System.out.println(Thread.holdsLock(LOCK) && !Thread.interrupted());
            }
        }

        try {
            LOCK.notifyAll();
        } catch (IllegalMonitorStateException expected) {
            System.out.println("unowned notify rejected");
        }
        try {
            LOCK.wait(1);
        } catch (IllegalMonitorStateException expected) {
            System.out.println("unowned wait rejected");
        }
    }
}
