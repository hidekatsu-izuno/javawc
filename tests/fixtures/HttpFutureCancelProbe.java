import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.util.ArrayDeque;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.Executor;
import java.util.concurrent.TimeUnit;

public class HttpFutureCancelProbe {
    static final class Queue implements Executor {
        final ArrayDeque<Runnable> tasks = new ArrayDeque<>();
        final Runnable[] head = new Runnable[1];

        public synchronized void execute(Runnable action) {
            if (!(action instanceof Runnable)) throw new AssertionError();
            if (head[0] == null) head[0] = action;
            else tasks.addLast(action);
        }

        synchronized Runnable next() {
            Runnable action = head[0];
            head[0] = tasks.pollFirst();
            return action;
        }
    }

    static String failure(Throwable cause) {
        String result = "";
        while (cause != null) {
            result += " " + cause;
            cause = cause.getCause();
        }
        return result;
    }

    static String state(CompletableFuture<?> future) {
        if (!future.isDone()) return "pending";
        try {
            future.join();
            return "done";
        } catch (RuntimeException error) {
            return (future.isCancelled() ? "cancelled" : "failed") + failure(error);
        }
    }

    static void check(String port, String kind, boolean interrupt) throws Exception {
        var queue = new Queue();
        var client = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1)
                .executor(queue).build();
        var req = HttpRequest.newBuilder(URI.create("http://127.0.0.1:" + port
                + "/" + kind + "/" + interrupt)).build();
        HttpResponse.BodyHandler<String> handler = HttpResponse.BodyHandlers.ofString();
        var root = kind.equals("custom")
                ? client.sendAsync(req, info -> handler.apply(info)) : client.sendAsync(req, handler);
        CompletableFuture<?> target;
        switch (kind) {
            case "root": target = root; break;
            case "fresh": target = root.newIncompleteFuture(); break;
            case "copy": target = root.copy(); break;
            default: target = root.thenApply(response -> response.statusCode()); break;
        }
        System.out.println(kind + " " + interrupt + " " + target.cancel(interrupt)
                + " " + target.cancel(interrupt) + " " + state(root) + " " + state(target));
        // Release the queued admission after recording the immediate state.
        long deadline = System.nanoTime() + (target == root ? 500_000_000L : 5_000_000_000L);
        while (System.nanoTime() < deadline) {
            var task = queue.next();
            if (task != null) task.run();
            else if (target != root && root.isDone()) break;
            else Thread.sleep(1);
        }
        System.out.println(state(root));
        if (target == root && interrupt) {
            try { root.get(); } catch (Exception error) { System.out.println(failure(error)); }
            try { root.getNow(null); } catch (Exception error) { System.out.println(failure(error)); }
            try { root.get(1, TimeUnit.SECONDS); } catch (Exception error) { System.out.println(failure(error)); }
        }
    }

    public static void main(String[] args) throws Exception {
        for (String kind : new String[]{"root", "fresh", "copy", "then", "custom"}) {
            check(args[0], kind, false);
            check(args[0], kind, true);
        }
    }
}
