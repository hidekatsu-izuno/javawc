import java.io.IOException;
import java.io.InputStream;
import java.io.UncheckedIOException;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse.BodyHandlers;
import java.net.http.HttpResponse.BodySubscribers;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.util.List;
import java.util.concurrent.Flow;

public class HttpSubscriberInterruptProbe {
    static final class Source implements Flow.Subscription {
        int cancelled;
        boolean failRequest;
        boolean failCancel;

        public void request(long count) {
            if (failRequest) throw new IllegalStateException("request failed");
        }

        public void cancel() {
            cancelled++;
            if (failCancel) throw new IllegalArgumentException("cancel failed");
        }
    }

    static List<ByteBuffer> buffers() {
        return List.of(ByteBuffer.wrap(new byte[]{1, 2}), ByteBuffer.wrap(new byte[]{3}));
    }

    static void failure(IOException error) {
        System.out.println(error + " cause=" + error.getCause() + " interrupted=" + Thread.interrupted());
        if (error.getCause() != null && error.getCause().getCause() != null)
            System.out.println("nested=" + error.getCause().getCause());
    }

    static void readFailure(InputStream stream) {
        try {
            throw new AssertionError("unexpected byte " + stream.read());
        } catch (IOException e) {
            failure(e);
        }
    }

    static void probe(String mode) throws Exception {
        System.out.println(mode);
        Source source = new Source();
        var subscriber = BodySubscribers.ofInputStream();
        InputStream stream = subscriber.getBody().toCompletableFuture().join();
        source.failRequest = mode.equals("request");
        subscriber.onSubscribe(source);
        switch (mode) {
            case "duplicate":
                Source other = new Source();
                other.failCancel = true;
                subscriber.onSubscribe(other);
                System.out.println("duplicate cancelled=" + other.cancelled);
                break;
            case "queued":
                subscriber.onNext(buffers());
                Thread.currentThread().interrupt();
                System.out.println(stream.read(new byte[0], 0, 0));
                break;
            case "partial":
                subscriber.onNext(buffers());
                System.out.println(stream.read());
                subscriber.onNext(buffers());
                Thread.currentThread().interrupt();
                System.out.println(stream.read());
                System.out.println(stream.read());
                break;
            case "waiting":
                Thread reader = Thread.currentThread();
                Thread interrupter = new Thread(() -> {
                    try { Thread.sleep(30); } catch (InterruptedException e) { throw new AssertionError(e); }
                    reader.interrupt();
                });
                interrupter.start();
                readFailure(stream);
                interrupter.join();
                break;
            case "eof":
                subscriber.onComplete();
                System.out.println(stream.read());
                Thread.currentThread().interrupt();
                System.out.println(stream.read() + " interrupted=" + Thread.interrupted());
                break;
            case "terminal":
                subscriber.onComplete();
                Thread.currentThread().interrupt();
                break;
        }
        if (!mode.equals("eof")) readFailure(stream);
        stream.close();
        System.out.println("cancelled=" + source.cancelled);
    }

    private static void network(String port, String mode) throws Exception {
        String base = "http://127.0.0.1:" + port + "/" + mode + "/";
        HttpClient client = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1).build();
        HttpRequest request = HttpRequest.newBuilder(URI.create(base + "body")).build();
        var handler = BodyHandlers.ofInputStream();
        if (mode.equals("buffered")) handler = BodyHandlers.buffering(handler, 1);
        var response = mode.equals("async") ? client.sendAsync(request, handler).join()
                : client.send(request, handler);
        try (InputStream stream = response.body()) {
            System.out.println(mode + " " + stream.getClass().getName() + " first=" + stream.read());
            Thread reader = Thread.currentThread();
            Thread interrupter = new Thread(() -> {
                try { Thread.sleep(50); } catch (InterruptedException e) { throw new AssertionError(e); }
                reader.interrupt();
            });
            interrupter.start();
            if (mode.equals("async")) {
                try {
                    stream.readNBytes(1);
                    throw new AssertionError("expected interrupted readNBytes");
                } catch (IOException error) {
                    failure(error);
                }
            } else {
                readFailure(stream);
            }
            interrupter.join();
            readFailure(stream);
        }
        HttpRequest check = HttpRequest.newBuilder(URI.create(base + "check")).build();
        System.out.println("connection=" + client.send(check, BodyHandlers.ofString()).body());
    }

    public static void main(String[] args) throws Exception {
        if (args.length > 0) {
            for (String mode : List.of("buffered", "direct", "async", "chunk-data", "chunk-cr", "chunk-size", "until-close")) network(args[0], mode);
        }
        for (String mode : List.of("queued", "partial", "terminal", "eof", "request", "duplicate", "waiting"))
            probe(mode);
        var lines = BodySubscribers.ofLines(StandardCharsets.UTF_8);
        Source source = new Source();
        lines.onSubscribe(source);
        lines.onNext(buffers());
        try (var stream = lines.getBody().toCompletableFuture().join()) {
            Thread.currentThread().interrupt();
            stream.findFirst();
            throw new AssertionError();
        } catch (UncheckedIOException error) {
            failure(error.getCause());
        }
        System.out.println("lines cancelled=" + source.cancelled);
    }
}
