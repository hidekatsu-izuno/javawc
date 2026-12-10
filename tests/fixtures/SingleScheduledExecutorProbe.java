import java.lang.reflect.Method;
import java.util.Arrays;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.Callable;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.ScheduledFuture;
import java.util.concurrent.ScheduledThreadPoolExecutor;
import java.util.concurrent.ThreadPoolExecutor;
import java.util.concurrent.TimeUnit;

public class SingleScheduledExecutorProbe {
    private static void printRejected(Runnable creation) {
        try {
            creation.run();
            System.out.println("accepted");
        } catch (NullPointerException expected) {
            System.out.println(expected.getClass().getSimpleName());
        }
    }

    private static final class RecordingPool extends ScheduledThreadPoolExecutor {
        String call;
        ScheduledFuture<?> last;

        RecordingPool() {
            super(1);
        }

        @Override
        public ScheduledFuture<?> schedule(Runnable task, long delay, TimeUnit unit) {
            call = "runnable";
            return last = super.schedule(task, delay, unit);
        }

        @Override
        public <V> ScheduledFuture<V> schedule(Callable<V> task, long delay, TimeUnit unit) {
            call = "callable";
            ScheduledFuture<V> future = super.schedule(task, delay, unit);
            last = future;
            return future;
        }
    }

    public static void main(String[] ignored) throws Exception {
        printRejected(() -> Executors.newSingleThreadScheduledExecutor(null));
        printRejected(() -> Executors.unconfigurableScheduledExecutorService(null));

        ScheduledExecutorService single = Executors.newSingleThreadScheduledExecutor();
        ScheduledExecutorService named = Executors.newSingleThreadScheduledExecutor(
                task -> new Thread(task, "scheduled-worker"));
        try {
            System.out.println(single.getClass().getName());
            System.out.println(single.getClass().getSuperclass().getName());
            System.out.println((single instanceof ThreadPoolExecutor) + ":" + (named instanceof ExecutorService));
            Future<Thread> first = named.schedule(Thread::currentThread, 0, TimeUnit.MILLISECONDS);
            Future<Thread> second = named.submit(Thread::currentThread);
            Thread worker = first.get(5, TimeUnit.SECONDS);
            System.out.println(worker.getName() + ":" + (worker == second.get(5, TimeUnit.SECONDS)));

            BlockingQueue<Boolean> rate = new LinkedBlockingQueue<>();
            BlockingQueue<Boolean> delay = new LinkedBlockingQueue<>();
            ScheduledFuture<?> rateTask = single.scheduleAtFixedRate(() -> rate.add(true), 0, 10, TimeUnit.MILLISECONDS);
            ScheduledFuture<?> delayTask = single.scheduleWithFixedDelay(() -> delay.add(true), 0, 10, TimeUnit.MILLISECONDS);
            boolean rateTwice = rate.poll(5, TimeUnit.SECONDS) != null && rate.poll(5, TimeUnit.SECONDS) != null;
            boolean delayTwice = delay.poll(5, TimeUnit.SECONDS) != null && delay.poll(5, TimeUnit.SECONDS) != null;
            System.out.println(rateTwice + ":" + delayTwice);
            System.out.println(rateTask.cancel(false) + ":" + delayTask.cancel(false));

            Method schedule = single.getClass().getDeclaredMethod("schedule", Callable.class, long.class, TimeUnit.class);
            System.out.println(schedule.getGenericReturnType().getTypeName());
            System.out.println(ThreadPoolExecutor.class.getMethod("getQueue").getGenericReturnType().getTypeName());
            Method wait = single.getClass().getMethod("awaitTermination", long.class, TimeUnit.class);
            System.out.println(Arrays.toString(wait.getExceptionTypes()));
        } finally {
            single.shutdownNow();
            named.shutdownNow();
        }
        System.out.println(single.awaitTermination(5, TimeUnit.SECONDS) + ":" + named.awaitTermination(5, TimeUnit.SECONDS));

        RecordingPool pool = new RecordingPool();
        ScheduledExecutorService view = Executors.unconfigurableScheduledExecutorService(pool);
        try {
            ScheduledFuture<String> callable = view.schedule(() -> "value", 0, TimeUnit.SECONDS);
            System.out.println((callable == pool.last) + ":" + pool.call + ":" + callable.get(5, TimeUnit.SECONDS));
            ScheduledFuture<?> runnable = view.schedule(() -> {}, 0, TimeUnit.SECONDS);
            System.out.println((runnable == pool.last) + ":" + pool.call + ":" + runnable.get(5, TimeUnit.SECONDS));
        } finally {
            view.shutdown();
        }
        System.out.println(pool.isShutdown() + ":" + view.awaitTermination(5, TimeUnit.SECONDS));
    }
}
