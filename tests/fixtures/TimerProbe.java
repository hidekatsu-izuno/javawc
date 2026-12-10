import java.util.Date;
import java.util.Timer;
import java.util.TimerTask;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;

public final class TimerProbe {
    private static TimerTask task(Runnable run) {
        return new TimerTask() { @Override public void run() { run.run(); } };
    }

    private static void await(CountDownLatch latch) {
        try {
            if (!latch.await(4, TimeUnit.SECONDS)) throw new AssertionError("timer did not wake");
        } catch (InterruptedException error) {
            throw new AssertionError(error);
        }
    }

    private static void failure(Runnable run) {
        try {
            run.run();
            System.out.println("ok");
        } catch (RuntimeException error) {
            System.out.println(error.getClass().getSimpleName() + ":" + error.getMessage());
        }
    }

    public static void main(String[] args) {
        Timer timer = new Timer("timer-probe", true);
        CountDownLatch blocker = new CountDownLatch(1);
        CountDownLatch release = new CountDownLatch(1);
        TimerTask holding = task(() -> { blocker.countDown(); await(release); });
        timer.schedule(holding, 0);
        await(blocker);
        TimerTask abandoned = task(() -> { throw new AssertionError("cancelled timer ran"); });
        timer.schedule(abandoned, 60000);
        System.out.println("purge=" + abandoned.cancel() + ":" + abandoned.cancel()
                + ":" + timer.purge() + ":" + timer.purge() + ":" + holding.cancel());
        failure(() -> timer.schedule(abandoned, 0));
        failure(() -> timer.schedule(task(() -> {}), -1));
        failure(() -> timer.scheduleAtFixedRate(task(() -> {}), 0, 0));
        failure(() -> timer.schedule(task(() -> {}), new Date(-1)));
        release.countDown();

        CountDownLatch one = new CountDownLatch(1);
        Date scheduled = new Date(System.currentTimeMillis() - 1000);
        timer.schedule(new TimerTask() {
            @Override public void run() {
                System.out.println("once=" + Thread.currentThread().getName() + ":"
                        + Thread.currentThread().isDaemon() + ":" + (scheduledExecutionTime() == scheduled.getTime()));
                one.countDown();
            }
        }, scheduled);
        await(one);

        CountDownLatch repeated = new CountDownLatch(1);
        timer.scheduleAtFixedRate(new TimerTask() {
            int count;
            @Override public void run() {
                if (++count == 3) {
                    System.out.println("rate=" + (scheduledExecutionTime() == scheduled.getTime() + 16) + ":" + cancel());
                    repeated.countDown();
                }
            }
        }, scheduled, 8);
        await(repeated);

        CountDownLatch delay = new CountDownLatch(1);
        timer.schedule(new TimerTask() {
            int count;
            long first;
            @Override public void run() {
                if (++count == 1) {
                    first = scheduledExecutionTime();
                } else {
                    System.out.println("delay=" + (scheduledExecutionTime() >= first + 8) + ":" + cancel());
                    delay.countDown();
                }
            }
        }, 0, 8);
        await(delay);
        timer.cancel();
        failure(() -> timer.schedule(task(() -> {}), 0));

        CountDownLatch unnamed = new CountDownLatch(1);
        Timer other = new Timer(true);
        other.schedule(task(() -> {
            System.out.println("default=" + Thread.currentThread().getName());
            unnamed.countDown();
        }), 0);
        await(unnamed);
        other.cancel();
    }
}
