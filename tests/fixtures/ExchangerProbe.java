import java.util.concurrent.CountDownLatch;
import java.util.concurrent.Exchanger;
import java.util.concurrent.SynchronousQueue;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;

public class ExchangerProbe {
    static void unavailable(Exchanger<String> x, long millis) throws InterruptedException {
        try {
            x.exchange("abandoned", millis, TimeUnit.MILLISECONDS);
            throw new AssertionError("unexpected match");
        } catch (TimeoutException expected) {
            System.out.println("timeout " + millis);
        }
    }

    static void interrupt(Exchanger<String> x) throws InterruptedException {
        Thread.currentThread().interrupt();
        try {
            x.exchange(null);
            throw new AssertionError("unexpected match");
        } catch (InterruptedException expected) {
            System.out.println("entry interrupt " + Thread.interrupted());
        }
        CountDownLatch ready = new CountDownLatch(1);
        Thread waiter = new Thread(() -> {
            try {
                ready.countDown();
                x.exchange("abandoned");
                throw new AssertionError("unexpected match");
            } catch (InterruptedException expected) {
                System.out.println("peer interrupt " + Thread.interrupted());
            }
        });
        waiter.start();
        ready.await();
        waiter.interrupt();
        waiter.join();
    }

    static void exchange(Exchanger<String> x) throws Exception {
        String[] given = { "A", null, "C", null };
        String[] other = { "B", "D", null, null };
        String[] got = new String[4];
        String[] received = new String[4];
        Thread partner = new Thread(() -> {
            try {
                for (int i = 0; i < 4; i++) {
                    got[i] = x.exchange(given[i]);
                }
            } catch (InterruptedException e) {
                throw new AssertionError(e);
            }
        });
        partner.start();
        for (int i = 0; i < 4; i++) {
            received[i] = x.exchange(other[i], 5, TimeUnit.SECONDS);
        }
        partner.join();
        for (int i = 0; i < 4; i++) {
            System.out.println(got[i] + "/" + received[i] + " " +
                    (got[i] == other[i] && received[i] == given[i]));
        }
    }

    static void queue() throws InterruptedException {
        SynchronousQueue<String> q = new SynchronousQueue<>();
        System.out.println(q.poll(1, TimeUnit.MILLISECONDS));
        System.out.println(q.offer("abandoned", 1, TimeUnit.MILLISECONDS));
        Thread sender = new Thread(() -> {
            try {
                q.put("handoff");
            } catch (InterruptedException e) {
                throw new AssertionError(e);
            }
        });
        sender.start();
        System.out.println(q.poll(5, TimeUnit.SECONDS));
        sender.join();
    }

    public static void main(String[] args) throws Exception {
        Exchanger<String> x = new Exchanger<>();
        try {
            x.exchange("abandoned", 0, null);
        } catch (NullPointerException expected) {
            System.out.println("null unit");
        }
        unavailable(x, -1);
        unavailable(x, 0);
        unavailable(x, 1);
        interrupt(x);
        unavailable(x, 0);
        exchange(x);
        unavailable(x, 0);
        queue();
    }
}
