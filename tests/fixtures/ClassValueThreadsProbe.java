import java.util.concurrent.CountDownLatch;

public class ClassValueThreadsProbe {
    static final class Racing extends ClassValue<Integer> {
        final CountDownLatch started = new CountDownLatch(1);
        final CountDownLatch resume = new CountDownLatch(1);
        int calls;

        protected Integer computeValue(Class<?> type) {
            int n = ++calls;
            if (n == 1) {
                started.countDown();
                try { resume.await(); }
                catch (InterruptedException e) { throw new AssertionError(e); }
            }
            return n;
        }
    }
    static void check(int mode) throws InterruptedException {
        Racing value = new Racing();
        int[] result = new int[1];
        Thread worker = new Thread(() -> result[0] = value.get(String.class));
        worker.start();
        value.started.await();
        if (mode != 0) System.out.println(value.get(String.class));
        if (mode != 1) value.remove(String.class);
        value.resume.countDown();
        worker.join();
        System.out.println(result[0] + "/" + value.get(String.class) + "/" + value.calls);
    }
    public static void main(String[] args) throws InterruptedException {
        for (int i = 0; i < 3; i++) check(i);
    }
}
