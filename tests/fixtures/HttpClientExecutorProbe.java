import java.io.IOException;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.net.http.HttpResponse.BodyHandlers;
import java.time.Duration;
import java.util.ArrayDeque;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CompletionException;
import java.util.concurrent.Executor;
import java.util.concurrent.RejectedExecutionException;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;
import java.util.concurrent.atomic.AtomicInteger;

public class HttpClientExecutorProbe {
    private static final class Inline implements Executor {
        final AtomicInteger calls = new AtomicInteger();
        final ThreadLocal<Boolean> running = new ThreadLocal<>();
        final int accepted;

        Inline(int accepted) {
            this.accepted = accepted;
        }

        @Override
        public void execute(Runnable command) {
            if (calls.incrementAndGet() > accepted) throw new RejectedExecutionException("deliberate");
            var previous = running.get();
            running.set(true);
            try {
                command.run();
            } finally {
                running.set(previous);
            }
        }
    }

    private static final class Queued implements Executor {
        final ArrayDeque<Runnable> work = new ArrayDeque<>();
        final ThreadLocal<Boolean> running = new ThreadLocal<>();

        @Override
        public synchronized void execute(Runnable command) {
            work.addLast(command);
        }

        synchronized Runnable take() {
            return work.pollFirst();
        }

        void run(Runnable command) {
            running.set(true);
            try {
                command.run();
            } finally {
                running.remove();
            }
        }
    }

    private static HttpClient.Builder client() {
        return HttpClient.newBuilder().proxy(HttpClient.Builder.NO_PROXY).version(HttpClient.Version.HTTP_1_1);
    }

    private static HttpRequest request(String base, String route) {
        return HttpRequest.newBuilder(URI.create(base + route)).timeout(Duration.ofSeconds(7)).build();
    }

    private static HttpResponse.BodyHandler<String> handler(ThreadLocal<Boolean> running, boolean[] calledInside) {
        return response -> {
            calledInside[0] = Boolean.TRUE.equals(running.get());
            return BodyHandlers.ofString().apply(response);
        };
    }

    private static void rejection(String base, boolean checkCompletionRejection) throws Exception {
        var rejected = client().executor(new Inline(0)).build();
        try {
            rejected.sendAsync(request(base, "/rejected-async"), BodyHandlers.ofString());
        } catch (RejectedExecutionException expected) {
            System.out.println("async initial rejection " + expected.getMessage());
        }
        if (!checkCompletionRejection) return;
        try {
            rejected.send(request(base, "/rejected-sync"), BodyHandlers.ofString());
        } catch (IOException expected) {
            System.out.println("sync rejection " + expected.getMessage() + " "
                    + (expected.getCause() instanceof RejectedExecutionException));
        }
        var afterAdmission = client().executor(new Inline(1)).build();
        try {
            var future = afterAdmission.sendAsync(request(base, "/rejected-completion"), BodyHandlers.ofString());
            System.out.println("async accepted before rejection " + (future != null));
            future.join();
        } catch (CompletionException expected) {
            System.out.println("async completion rejection " + expected.getCause().getMessage() + " "
                    + (expected.getCause() instanceof RejectedExecutionException));
        }
    }

    private static void queued(String base) throws Exception {
        var queue = new Queued();
        var client = client().executor(queue).build();
        var control = client().build();
        boolean[] calledInside = {false};
        var future = client.sendAsync(request(base, "/queued"), handler(queue.running, calledInside));
        var admission = queue.take();
        try {
            future.get(4, TimeUnit.MILLISECONDS);
        } catch (TimeoutException expected) {
            System.out.println("deferred " + (admission != null) + " " + !future.isDone() + " "
                    + control.send(request(base, "/count?route=/queued"), BodyHandlers.ofString()).body());
        }
        queue.run(admission);
        long limit = System.nanoTime() + 5_000_000_000L;
        while (!future.isDone() && System.nanoTime() < limit) {
            var next = queue.take();
            if (next == null) Thread.sleep(1);
            else queue.run(next);
        }
        System.out.println("queued response " + future.get(1, TimeUnit.SECONDS).body() + " " + calledInside[0]);
        var pending = client.sendAsync(request(base, "/cancelled"), BodyHandlers.ofString());
        var task = queue.take();
        System.out.println("cancelled " + pending.cancel(true));
        queue.run(task);
        System.out.println("cancelled wire " + control.send(request(base, "/count?route=/cancelled"), BodyHandlers.ofString()).body());
    }

    private static void worker(String base) throws Exception {
        ThreadLocal<Boolean> running = new ThreadLocal<>();
        boolean[] calledInside = {false};
        Executor worker = command -> new Thread(() -> {
            running.set(true);
            try {
                command.run();
            } finally {
                running.remove();
            }
        }, "executor-worker").start();
        var client = client().executor(worker).build();
        CompletableFuture<HttpResponse<String>> future = client.sendAsync(request(base, "/worker"), handler(running, calledInside));
        System.out.println("worker joined " + future.join().body() + " " + calledInside[0]);
        calledInside[0] = false;
        var direct = client.send(request(base, "/worker-sync"), handler(running, calledInside));
        System.out.println("worker sync " + direct.body() + " " + calledInside[0]);
    }

    public static void main(String[] args) throws Exception {
        var executor = new Inline(10000);
        var builder = client();
        var original = builder.build();
        System.out.println("builder " + (builder.executor(executor) == builder));
        var client = builder.build();
        builder.executor(Runnable::run);
        System.out.println("snapshot " + original.executor().isEmpty() + " " + (client.executor().get() == executor));
        try {
            builder.executor(null);
        } catch (NullPointerException expected) {
            System.out.println("null executor rejected");
        }
        if (args.length == 0) return;
        String base = "http://127.0.0.1:" + args[0];
        boolean[] inside = {false};
        var future = client.sendAsync(request(base, "/async"), handler(executor.running, inside));
        System.out.println("async submitted " + (executor.calls.get() > 0));
        System.out.println("async response " + future.join().body() + " " + inside[0]);
        inside[0] = false;
        var response = client.send(request(base, "/sync"), handler(executor.running, inside));
        System.out.println("sync response " + response.body() + " " + inside[0]);
        rejection(base, args.length == 1);
        queued(base);
        worker(base);
    }
}
