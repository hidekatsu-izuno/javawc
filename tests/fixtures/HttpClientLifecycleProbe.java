import java.io.IOException;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse.BodyHandlers;
import java.time.Duration;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CompletionException;

public class HttpClientLifecycleProbe {
    private static final Duration WAIT = Duration.ofSeconds(3);

    private static HttpClient client() {
        return HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1).build();
    }

    private static HttpRequest request(String root, String path) {
        return HttpRequest.newBuilder(URI.create(root + path)).build();
    }

    private static String failure(CompletableFuture<?> future) {
        try {
            future.join();
            return "completed";
        } catch (CompletionException e) {
            Throwable cause = e.getCause();
            return cause.getClass().getSimpleName() + " " + cause.getMessage();
        }
    }

    private static void idle() throws Exception {
        HttpClient idle = client();
        System.out.println("open " + idle.isTerminated()
                + " " + idle.awaitTermination(Duration.ofMillis(0))
                + " " + idle.awaitTermination(Duration.ofMillis(-1)));
        try {
            idle.awaitTermination(null);
        } catch (NullPointerException expected) {
            System.out.println("null duration rejected");
        }

        Thread.currentThread().interrupt();
        try {
            idle.awaitTermination(WAIT);
        } catch (InterruptedException expected) {
            System.out.println("interrupt cleared " + !Thread.currentThread().isInterrupted());
        }

        Thread stop = new Thread(idle::shutdown);
        stop.start();
        System.out.println("other thread shutdown " + idle.awaitTermination(WAIT));
        stop.join();
        idle.shutdown();
        idle.shutdownNow();
        idle.close();

        Thread.currentThread().interrupt();
        System.out.println("closed " + idle.isTerminated() + " "
                + idle.awaitTermination(WAIT) + " " + Thread.interrupted());
    }

    private static void rejection(HttpClient closed, String root) throws Exception {
        var request = request(root, "/rejected");
        try {
            closed.send(request, BodyHandlers.ofString());
            throw new AssertionError("closed client accepted send");
        } catch (IOException e) {
            System.out.println("rejected send " + e + " cause=" + e.getCause());
        }
        Thread.currentThread().interrupt();
        try {
            closed.send(request, BodyHandlers.ofString());
            throw new AssertionError("interrupted send accepted");
        } catch (InterruptedException expected) {
            System.out.println("rejected interrupt cleared " + !Thread.interrupted());
        }
        var future = closed.sendAsync(request, BodyHandlers.ofString());
        System.out.println("rejected async " + future.isCompletedExceptionally() + " " + failure(future));
    }

    private static void control(HttpClient peer, String root, String path) throws Exception {
        int status = peer.send(request(root, path), BodyHandlers.discarding()).statusCode();
        if (status != 200) {
            throw new AssertionError("unexpected control status " + status);
        }
    }

    private static void orderly(HttpClient peer, String root) throws Exception {
        HttpClient client = client();
        var response = client.sendAsync(request(root, "/ordered"), BodyHandlers.ofString());
        control(peer, root, "/wait/ordered");
        client.shutdown();
        client.shutdown();
        System.out.println("waiting " + client.isTerminated() + " "
                + client.awaitTermination(Duration.ofMillis(15)) + " " + response.isDone());
        rejection(client, root);

        Thread release = new Thread(() -> {
            try {
                control(peer, root, "/release/ordered");
            } catch (Exception e) {
                throw new AssertionError(e);
            }
        });
        release.start();
        client.close();
        release.join();
        System.out.println("drained " + client.isTerminated() + " " + response.join().body());
    }

    private static void live(HttpClient peer, String root) throws Exception {
        HttpClient client = client();
        var response = client.send(request(root, "/body"), BodyHandlers.ofInputStream());
        client.shutdown();
        System.out.println("body open " + (char) response.body().read() + " "
                + client.awaitTermination(Duration.ofMillis(0)));
        response.body().close();
        control(peer, root, "/release/body");
        System.out.println("body closed " + client.awaitTermination(WAIT));
        client.close();
    }

    private static void force(HttpClient peer, String root, boolean interrupt) throws Exception {
        HttpClient client = client();
        String path = interrupt ? "/aborted-close" : "/aborted-now";
        var response = client.sendAsync(request(root, path), BodyHandlers.ofString());
        control(peer, root, "/wait" + path);
        if (interrupt) {
            Thread.currentThread().interrupt();
            client.close();
            System.out.println("close restored interrupt " + Thread.interrupted());
        } else {
            client.shutdownNow();
            client.shutdownNow();
        }
        System.out.println("aborted " + client.awaitTermination(WAIT) + " " + failure(response));
        control(peer, root, "/release" + path);
        client.close();
    }

    public static void main(String[] args) throws Exception {
        idle();
        if (args.length == 0) {
            return;
        }
        String root = "http://127.0.0.1:" + args[0];
        HttpClient closed = client();
        closed.close();
        rejection(closed, root);
        try (var peer = client()) {
            orderly(peer, root);
            live(peer, root);
            force(peer, root, false);
            force(peer, root, true);
        }
    }
}
