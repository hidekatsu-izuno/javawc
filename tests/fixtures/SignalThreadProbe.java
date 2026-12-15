import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import sun.misc.Signal;
import sun.misc.SignalHandler;

public class SignalThreadProbe {
    private static final InheritableThreadLocal<String> local = new InheritableThreadLocal<>();

    static class Receiver implements SignalHandler {
        final CountDownLatch entered = new CountDownLatch(1);
        final CountDownLatch release = new CountDownLatch(1);
        final CountDownLatch finished = new CountDownLatch(1);
        Thread worker;
        Signal signal;
        String details;

        public void handle(Signal received) {
            worker = Thread.currentThread();
            signal = received;
            details = worker.getName() + " " + worker.getThreadGroup().getName()
                    + " " + worker.isDaemon() + " " + worker.getPriority()
                    + " " + (worker.getContextClassLoader() == ClassLoader.getSystemClassLoader())
                    + " " + local.get();
            entered.countDown();
            try {
                if (!release.await(5, TimeUnit.SECONDS)) throw new AssertionError("blocked caller");
            } catch (InterruptedException e) {
                throw new AssertionError(e);
            }
            finished.countDown();
        }
    }

    static void await(CountDownLatch latch) throws InterruptedException {
        if (!latch.await(5, TimeUnit.SECONDS)) throw new AssertionError("missing callback");
    }

    private static void checkFailure(Signal signal) throws InterruptedException {
        Thread.UncaughtExceptionHandler saved = Thread.getDefaultUncaughtExceptionHandler();
        CountDownLatch caught = new CountDownLatch(1);
        RuntimeException failure = new RuntimeException("handler");
        try {
            Thread.setDefaultUncaughtExceptionHandler((thread, cause) -> {
                if (thread == Thread.currentThread() && cause == failure) caught.countDown();
            });
            Signal.handle(signal, received -> { throw failure; });
            Signal.raise(signal);
            await(caught);
            System.out.println("uncaught on worker");
        } finally {
            Thread.setDefaultUncaughtExceptionHandler(saved);
        }
    }

    public static void main(String[] args) throws Exception {
        try {
            new Signal("SIGUSR1");
            throw new AssertionError("invalid name");
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        local.set("caller");
        Signal registered = new Signal("USR2");
        Receiver first = new Receiver();
        Receiver second = new Receiver();
        SignalHandler old = Signal.handle(registered, first);
        try {
            Signal.raise(new Signal("USR2"));
            await(first.entered);
            System.out.println(first.details);
            System.out.println(first.worker != Thread.currentThread() && first.signal == registered);
            System.out.println(Signal.handle(registered, second) == first);
            Signal.raise(new Signal("USR2"));
            await(second.entered);
            System.out.println(second.worker != first.worker && second.signal == registered);
            System.out.println(first.worker.getId() != Thread.currentThread().getId()
                    && first.worker.getId() != second.worker.getId());
            second.release.countDown();
            await(second.finished);
            first.release.countDown();
            await(first.finished);
            System.out.println(Signal.handle(registered, SignalHandler.SIG_IGN) == second);
            try {
                Signal.raise(registered);
                throw new AssertionError("ignored signal");
            } catch (IllegalArgumentException expected) {
                System.out.println(expected.getMessage());
            }
            checkFailure(registered);
        } finally {
            first.release.countDown();
            second.release.countDown();
            Signal.handle(registered, old);
            local.remove();
        }
    }
}
