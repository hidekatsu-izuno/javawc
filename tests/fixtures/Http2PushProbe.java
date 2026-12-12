import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.net.http.HttpResponse.BodyHandlers;
import java.net.http.HttpResponse.PushPromiseHandler;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.TimeUnit;
import javax.net.ssl.SSLHandshakeException;

public class Http2PushProbe {
    public static void main(String[] args) throws Exception {
        boolean tls = args.length > 1;
        String base = (tls ? "https" : "http") + "://127.0.0.1:" + args[0];
        var running = new ThreadLocal<Boolean>();
        var client = HttpClient.newBuilder().version(HttpClient.Version.HTTP_2)
            .executor(task -> {
                var previous = running.get();
                running.set(true);
                try {
                    task.run();
                } finally {
                    running.set(previous);
                }
            }).build();
        var request = HttpRequest.newBuilder(URI.create(base + "/push")).build();
        var map = new ConcurrentHashMap<HttpRequest, CompletableFuture<HttpResponse<String>>>();
        var accepted = PushPromiseHandler.of(r -> BodyHandlers.ofString(), map);
        PushPromiseHandler<String> handler = (source, promised, acceptor) -> {
            if (promised.uri().getPath().equals("/style")) {
                accepted.applyPushPromise(source, promised, acceptor);
            }
        };
        var pending = client.sendAsync(request, BodyHandlers.ofString(), handler);
        if (tls && args[1].equals("untrusted")) {
            try {
                pending.get(5, TimeUnit.SECONDS);
                throw new AssertionError("accepted untrusted server");
            } catch (ExecutionException failure) {
                if (!(failure.getCause() instanceof SSLHandshakeException) || !map.isEmpty()) {
                    throw failure;
                }
                System.out.println("untrusted server rejected");
            }
            return;
        }
        var main = pending.get(5, TimeUnit.SECONDS);
        System.out.println(main.version() + " " + main.statusCode() + " " + main.body());
        System.out.println(map.size());
        var child = map.values().iterator().next().get(5, TimeUnit.SECONDS);
        System.out.println(child.request().headers().firstValue(":path").orElse("missing"));
        System.out.println(child.request().version());
        System.out.println(child.version() + " " + child.statusCode() + " " + child.body());
        System.out.println(child.request().method() + " " + child.uri().getPath());

        var next = HttpRequest.newBuilder(URI.create(base + "/again")).build();
        var other = new ConcurrentHashMap<HttpRequest, CompletableFuture<HttpResponse<String>>>();
        var inExecutor = new CompletableFuture<Boolean>();
        var duplicate = new CompletableFuture<String>();
        var second = client.sendAsync(next, BodyHandlers.ofString(), (source, promised, acceptor) -> {
            other.put(promised, acceptor.apply(info -> {
                inExecutor.complete(Boolean.TRUE.equals(running.get()));
                return BodyHandlers.ofString().apply(info);
            }));
            try {
                acceptor.apply(BodyHandlers.ofString());
                duplicate.complete("accepted twice");
            } catch (IllegalStateException expected) {
                duplicate.complete(expected.getMessage());
            }
        }).get(5, TimeUnit.SECONDS);
        if (!second.body().equals("reused") || map.size() != 1 || other.size() != 1) {
            throw new AssertionError("push did not use the second request on stream 3");
        }
        System.out.println(second.body());
        var pushed = other.values().iterator().next().get(5, TimeUnit.SECONDS);
        System.out.println("handler in executor " + inExecutor.get(5, TimeUnit.SECONDS));
        System.out.println("duplicate " + duplicate.get(5, TimeUnit.SECONDS));
        System.out.println(pushed.uri().getPath() + " " + pushed.body());
        System.out.println(map.size() + " " + other.size());
        if (tls) {
            var session = main.sslSession().orElseThrow();
            for (var response : java.util.List.of(main, child, second, pushed)) {
                var ssl = response.sslSession().orElseThrow();
                System.out.println(response.uri().getScheme() + " " + ssl.getProtocol()
                    + " " + ssl.getPeerHost() + " " + (ssl.getPeerPort() == response.uri().getPort())
                    + " " + ssl.getPeerCertificates().length
                    + " " + ssl.getCipherSuite().equals(session.getCipherSuite())
                    + " " + java.util.Arrays.equals(ssl.getId(), session.getId()));
            }
        }
    }
}
