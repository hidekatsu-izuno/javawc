import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse.BodyHandler;
import java.net.http.HttpResponse.BodyHandlers;
import java.time.Duration;
import java.util.ArrayDeque;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.Executor;
import java.util.concurrent.TimeUnit;

public class HttpExecutorShutdownProbe {
    private static final class Queued implements Executor {
        private final ArrayDeque<Runnable> work = new ArrayDeque<>();

        @Override
        public synchronized void execute(Runnable command) {
            work.addLast(command);
        }

        synchronized Runnable take() {
            return work.pollFirst();
        }
    }

    private static HttpClient.Builder client() {
        return HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1).proxy(HttpClient.Builder.NO_PROXY);
    }

    private static HttpRequest request(String root, String path) {
        return HttpRequest.newBuilder(URI.create(root + path)).build();
    }

    private static void check(String root, String route, boolean force, boolean customHandler) throws Exception {
        var queue = new Queued();
        var control = client().build();
        var owner = client().executor(queue).build();
        var called = new boolean[1];
        BodyHandler<String> handler = customHandler ? info -> {
            called[0] = true;
            return BodyHandlers.ofString().apply(info);
        } : BodyHandlers.ofString();
        var response = owner.sendAsync(request(root, route), handler);

        boolean sent = false;
        long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(3);
        while (System.nanoTime() < deadline) {
            var next = queue.take();
            if (next != null) next.run();
            String count = control.send(request(root, "/count?route=" + route), BodyHandlers.ofString()).body();
            if (Integer.parseInt(count) > 0) {
                sent = true;
                break;
            }
            Thread.sleep(1);
        }
        if (!sent) throw new AssertionError("request never sent");
        Thread.sleep(200);
        if (response.isDone()) throw new AssertionError("executor did not hold response");
        if (force) owner.shutdownNow();
        else owner.shutdown();
        if (force) owner.awaitTermination(Duration.ofSeconds(1));
        System.out.println(route + " paused " + response.isDone() + " " + owner.isTerminated()
                + " " + owner.awaitTermination(Duration.ofMillis(0)));

        deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(3);
        while (!response.isDone() && System.nanoTime() < deadline) {
            var next = queue.take();
            if (next == null) Thread.sleep(1);
            else next.run();
        }
        if (force) {
            Runnable queued;
            while ((queued = queue.take()) != null) queued.run();
            try {
                response.get(1, TimeUnit.SECONDS);
                throw new AssertionError("aborted response succeeded");
            } catch (ExecutionException expected) {
                Throwable cause = expected.getCause();
                System.out.println(route + " " + cause.getClass().getSimpleName() + " " + cause.getMessage()
                        + " " + called[0]);
            }
        } else {
            System.out.println(route + " drained " + response.get(1, TimeUnit.SECONDS).body()
                    + " " + owner.awaitTermination(Duration.ofSeconds(1)));
        }
    }

    public static void main(String[] args) throws Exception {
        String root = "http://127.0.0.1:" + args[0];
        check(root, "/executor-shutdown", false, false);
        check(root, "/executor-forced", true, false);
        check(root, "/executor-forced-custom", true, true);
    }
}
