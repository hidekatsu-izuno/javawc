public class ThreadLifecycleProbe {
    private static final Object MONITOR = new Object();
    private static int shared;

    static final class Worker extends Thread {
        Worker() {
            super("worker");
        }

        @Override
        public void run() {
            synchronized (MONITOR) {
                System.out.println(Thread.currentThread() == this);
                System.out.println(Thread.holdsLock(MONITOR));
                shared = 42;
            }
        }
    }

    public static void main(String[] args) throws Exception {
        Thread main = Thread.currentThread();
        System.out.println(main.getName());
        System.out.println(main.getId() > 0 && !main.isDaemon());
        Worker worker = new Worker();
        System.out.println(worker.getName());
        System.out.println(worker.getId() != main.getId());
        worker.setDaemon(true);
        System.out.println(worker.isDaemon());
        synchronized (MONITOR) {
            worker.start();
            System.out.println(worker.isAlive());
            Thread.sleep(10);
            System.out.println(shared);
            try {
                worker.setDaemon(false);
            } catch (IllegalThreadStateException expected) {
                System.out.println("started thread keeps its daemon status");
            }
        }
        worker.join();
        System.out.println(shared);
        System.out.println(worker.isAlive());
        try {
            worker.start();
        } catch (IllegalThreadStateException expected) {
            System.out.println("terminated thread cannot restart");
        }

        Thread sleeper = new Thread(() -> {
            try {
                Thread.sleep(60000);
            } catch (InterruptedException expected) {
                System.out.println("sleep interrupted");
                System.out.println(!Thread.currentThread().isInterrupted());
            }
        }, "sleeper");
        sleeper.start();
        sleeper.join(1);
        System.out.println(sleeper.isAlive());
        sleeper.interrupt();
        sleeper.join();

        new Thread(() -> {
            try {
                Thread.sleep(5, 1);
            } catch (InterruptedException unexpected) {
                throw new AssertionError(unexpected);
            }
            System.out.println("foreground finished");
        }).start();
        Thread daemon = new Thread(() -> {
            try {
                Thread.sleep(60000);
                System.out.println("unexpected daemon completion");
            } catch (InterruptedException unexpected) {
                throw new AssertionError(unexpected);
            }
        });
        daemon.setDaemon(true);
        daemon.start();
    }
}
