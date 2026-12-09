import java.io.File;
import java.io.FileNotFoundException;
import java.io.FileOutputStream;
import java.io.UncheckedIOException;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.time.Duration;
import java.util.concurrent.Flow;

public class HttpFilePublisherProbe {
    private static final class Probe implements Flow.Subscriber<ByteBuffer> {
        Flow.Subscription subscription;
        final boolean more;
        final boolean stop;
        long size;
        int hash = 1;
        int callbacks;
        boolean complete;
        Throwable failure;

        Probe(boolean more, boolean stop) {
            this.more = more;
            this.stop = stop;
        }

        public void onSubscribe(Flow.Subscription value) {
            subscription = value;
        }

        public void onNext(ByteBuffer buffer) {
            callbacks++;
            size += buffer.remaining();
            while (buffer.hasRemaining()) {
                hash = hash * 31 + buffer.get();
            }
            if (stop) {
                subscription.cancel();
            } else if (more) {
                subscription.request(1);
            }
        }

        public void onError(Throwable value) {
            failure = value;
        }

        public void onComplete() {
            complete = true;
        }
    }

    private static HttpRequest request(String address, HttpRequest.BodyPublisher publisher) {
        return HttpRequest.newBuilder(URI.create(address)).timeout(Duration.ofSeconds(8))
                .POST(publisher).build();
    }

    public static void main(String[] args) throws Exception {
        var body = HttpRequest.BodyPublishers.ofFile(Path.of("body.bin"));
        System.out.println("length " + body.contentLength());
        var demand = new Probe(true, false);
        body.subscribe(demand);
        System.out.println("before demand " + demand.callbacks);
        demand.subscription.request(1);
        System.out.println("after demand " + demand.size + " " + demand.hash + " " + demand.complete);
        var stopped = new Probe(false, true);
        body.subscribe(stopped);
        stopped.subscription.request(Long.MAX_VALUE);
        stopped.subscription.request(Long.MAX_VALUE);
        System.out.println("cancelled " + stopped.callbacks + " " + stopped.complete);
        var bad = new Probe(false, false);
        body.subscribe(bad);
        bad.subscription.request(0);
        System.out.println("bad demand " + bad.callbacks + " " + (bad.failure instanceof IllegalArgumentException));
        var small = new Probe(false, false);
        HttpRequest.BodyPublishers.ofFile(Path.of("small.bin")).subscribe(small);
        small.subscription.request(1);
        System.out.println("exact demand " + small.size + " " + small.complete);
        var empty = new Probe(false, false);
        HttpRequest.BodyPublishers.ofFile(Path.of("empty.bin")).subscribe(empty);
        empty.subscription.request(1);
        System.out.println("empty " + empty.size + " " + empty.complete);
        var resized = HttpRequest.BodyPublishers.ofFile(Path.of("small.bin"));
        try (var output = new FileOutputStream("small.bin", true)) {
            output.write(19);
        }
        System.out.println("resized " + resized.contentLength());

        try {
            HttpRequest.BodyPublishers.ofFile(Path.of("missing.bin"));
            System.out.println("missing false");
        } catch (FileNotFoundException expected) {
            System.out.println("missing " + expected.getMessage().equals("missing.bin not found"));
        }
        var removed = HttpRequest.BodyPublishers.ofFile(Path.of("removed.bin"));
        System.out.println("removed " + new File("removed.bin").delete());
        var unavailable = new Probe(false, false);
        try {
            removed.subscribe(unavailable);
            System.out.println("open failed " + (unavailable.failure instanceof FileNotFoundException));
        } catch (UncheckedIOException failure) {
            System.out.println("open threw " + (failure.getCause() instanceof FileNotFoundException));
        }
        System.out.println("removed length " + removed.contentLength());

        String server = "http://127.0.0.1:" + args[0];
        HttpClient client = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1)
                .followRedirects(HttpClient.Redirect.NORMAL).build();
        var replay = client.send(request(server + "/replay", body), HttpResponse.BodyHandlers.ofString());
        System.out.println("redirect " + replay.previousResponse().get().headers().firstValue("X-Body").get());
        System.out.println("echo " + replay.body());
        var async = client.sendAsync(request(server + "/echo", body), HttpResponse.BodyHandlers.ofString());
        System.out.println("async " + async.join().body());

        if (args.length > 1) {
            String h2 = "http://127.0.0.1:" + args[1];
            HttpClient multiplexed = HttpClient.newHttpClient();
            var warm = multiplexed.send(HttpRequest.newBuilder(URI.create(h2 + "/echo")).build(),
                    HttpResponse.BodyHandlers.discarding());
            var upload = multiplexed.send(request(h2 + "/echo", body), HttpResponse.BodyHandlers.ofString());
            System.out.println("http2 " + warm.version() + " " + upload.version() + " " + upload.body());
        }
    }
}
