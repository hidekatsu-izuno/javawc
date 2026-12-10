import java.io.ByteArrayInputStream;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpRequest.BodyPublishers;
import java.net.http.HttpResponse.BodyHandlers;
import java.net.http.HttpTimeoutException;
import java.nio.charset.StandardCharsets;
import java.time.Duration;
import java.util.concurrent.atomic.AtomicBoolean;

public class HttpExpectContinueProbe {
    private static HttpRequest.Builder builder(String origin, String path) {
        return HttpRequest.newBuilder(URI.create(origin + path)).timeout(Duration.ofSeconds(12));
    }

    private static void accessors() {
        var builder = builder("http://127.0.0.1:1", "/");
        var original = builder.expectContinue(true).header("x", "drop").build();
        var copy = HttpRequest.newBuilder(original, (name, value) -> !name.equals("x")).build();
        System.out.println("expect flags " + original.expectContinue() + " " + copy.expectContinue()
                + " " + copy.headers().firstValue("x").isEmpty()
                + " " + builder.copy().expectContinue(false).build().expectContinue()
                + " " + builder.build().expectContinue()
                + " " + HttpRequest.newBuilder(original.uri()).build().expectContinue());
    }

    private static void exchange(String origin, HttpClient.Version version) throws Exception {
        var client = HttpClient.newBuilder().version(version)
                .followRedirects(HttpClient.Redirect.NORMAL).build();
        AtomicBoolean opened = new AtomicBoolean();
        var publisher = BodyPublishers.ofInputStream(() -> {
            if (!opened.compareAndSet(false, true)) {
                throw new AssertionError("publisher opened twice");
            }
            return new ByteArrayInputStream("stream-data".getBytes(StandardCharsets.US_ASCII));
        });

        var rejected = client.send(builder(origin, "/reject").expectContinue(true).POST(publisher).build(),
                BodyHandlers.ofString());
        System.out.println("rejected " + rejected.version() + " " + rejected.statusCode() + " "
                + rejected.body() + " " + opened.get());

        var continued = client.sendAsync(builder(origin, "/continue").expectContinue(true).POST(publisher).build(),
                BodyHandlers.ofString()).join();
        System.out.println("continued " + continued.version() + " " + continued.statusCode() + " "
                + continued.body() + " " + opened.get());

        var fixed = client.send(builder(origin, "/continue").expectContinue(true)
                .POST(BodyPublishers.ofString("fixed-data")).build(), BodyHandlers.ofString());
        System.out.println("fixed " + fixed.version() + " " + fixed.body());

        AtomicBoolean subscribed = new AtomicBoolean();
        var flow = BodyPublishers.fromPublisher(subscriber -> {
            subscribed.set(true);
            BodyPublishers.ofString("flow-data").subscribe(subscriber);
        }, 9);
        var flowRejected = client.send(builder(origin, "/reject").expectContinue(true).POST(flow).build(),
                BodyHandlers.ofString());
        System.out.println("flow rejected " + flowRejected.statusCode() + " " + subscribed.get());
        var flowContinued = client.sendAsync(builder(origin, "/continue").expectContinue(true).POST(flow).build(),
                BodyHandlers.ofString()).join();
        System.out.println("flow continued " + flowContinued.body() + " " + subscribed.get());

        opened.set(false);
        var redirected = client.send(builder(origin, "/redirect").expectContinue(true).POST(publisher).build(),
                BodyHandlers.ofString());
        System.out.println("redirected " + redirected.version() + " " + redirected.previousResponse().get().statusCode()
                + " " + redirected.request().expectContinue() + " " + redirected.body() + " " + opened.get());
    }

    private static void fallback(String origin) throws Exception {
        var client = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1).build();
        var request = builder(origin, "/").timeout(Duration.ofSeconds(9)).expectContinue(true)
                .POST(BodyPublishers.ofString("body")).build();
        try {
            var response = client.send(request, BodyHandlers.ofString());
            System.out.println("fallback " + response.statusCode() + " " + response.body());
        } catch (HttpTimeoutException timeout) {
            System.out.println("fallback " + timeout.getClass().getSimpleName());
        }
    }

    public static void main(String[] args) throws Exception {
        accessors();
        if (args.length > 1 && args[1].equals("no-100")) {
            fallback(args[0]);
        } else if (args.length != 0) {
            exchange(args[0], args[0].startsWith("https:") || args.length > 1
                    ? HttpClient.Version.HTTP_2 : HttpClient.Version.HTTP_1_1);
        }
    }
}
