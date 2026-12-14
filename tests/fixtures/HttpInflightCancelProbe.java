import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.util.ArrayDeque;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.Executor;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;

public class HttpInflightCancelProbe {
    static final class Gate implements Executor {
        final ArrayDeque<Runnable> tasks = new ArrayDeque<>();
        volatile boolean hold;

        public void execute(Runnable task) {
            synchronized (tasks) {
                if (hold) {
                    tasks.addLast(task);
                    return;
                }
            }
            task.run();
        }

        void release() {
            hold = false;
            while (true) {
                Runnable task;
                synchronized (tasks) { task = tasks.pollFirst(); }
                if (task == null) return;
                task.run();
            }
        }
    }

    static HttpRequest request(String base, String operation) {
        return HttpRequest.newBuilder(URI.create(base + operation)).build();
    }

    static String state(CompletableFuture<?> future) throws Exception {
        try {
            future.get(3, TimeUnit.SECONDS);
            return "ok";
        } catch (Exception error) {
            String result = future.isCancelled() ? "cancelled" : "failed";
            for (Throwable t = error; t != null; t = t.getCause())
                result += " " + t.getClass().getSimpleName();
            return result;
        }
    }

    static void check(HttpClient control, String base, String mode, boolean custom,
                      boolean dependent, boolean interrupt) throws Exception {
        var executor = new Gate();
        var client = mode.equals("default") ? control
                : HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1)
                            .executor(executor).build();
        base += "/" + mode + "-" + custom + "-" + dependent + "-" + interrupt + "/";
        var handler = HttpResponse.BodyHandlers.ofString();
        var req = request(base, "body");
        var root = custom ? client.sendAsync(req, info -> handler.apply(info))
                          : client.sendAsync(req, handler);
        var target = dependent ? root.copy() : root;
        if (!control.send(request(base, "started"), handler).body().equals("ready"))
            throw new AssertionError("no response headers");
        // Drive callbacks while the server withholds the second byte.
        try {
            root.get(120, TimeUnit.MILLISECONDS);
            throw new AssertionError("body completed early");
        } catch (TimeoutException expected) {}
        // Hold only the delivery, after admission and receipt of headers.
        executor.hold = mode.equals("paused");
        boolean cancelled = target.cancel(interrupt);
        String disconnected = control.send(request(base, "check"), handler).body();
        if (disconnected.equals("timeout")) throw new AssertionError("server did not finish");
        String pending = "";
        if (executor.hold) {
            // The server has released the last byte. Allow delivery to queue.
            if (!root.isDone()) {
                try { root.get(80, TimeUnit.MILLISECONDS); } catch (Exception expected) {}
            }
            pending = " before release " + root.isDone() + " " + target.isDone();
            executor.release();
        }
        System.out.println(mode + " " + custom + " " + dependent + " " + interrupt + " " + cancelled
                + " " + disconnected + " " + state(root) + " " + state(target) + pending);
    }

    public static void main(String[] args) throws Exception {
        var client = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1).build();
        boolean[] choices = {false, true};
        String base = "http://127.0.0.1:" + args[0];
        for (String mode : new String[]{"default", "direct", "paused"})
            for (boolean custom : choices)
                for (boolean dependent : choices)
                    for (boolean interrupt : choices)
                        check(client, base, mode, custom, dependent, interrupt);
    }
}
