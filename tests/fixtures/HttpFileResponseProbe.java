import java.io.File;
import java.io.IOException;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.ByteBuffer;
import java.nio.channels.NonWritableChannelException;
import java.nio.file.FileAlreadyExistsException;
import java.nio.file.NoSuchFileException;
import java.nio.file.OpenOption;
import java.nio.file.Path;
import java.time.Duration;
import java.util.List;
import java.util.concurrent.CompletionException;
import java.util.concurrent.Flow;

import static java.net.http.HttpResponse.BodyHandlers;
import static java.net.http.HttpResponse.BodySubscribers;
import static java.nio.file.StandardOpenOption.*;

public class HttpFileResponseProbe {
    static final class Subscription implements Flow.Subscription {
        long demand;
        boolean cancelled;

        public void request(long count) {
            demand += count;
        }

        public void cancel() {
            cancelled = true;
        }
    }

    private static HttpRequest request(String address) {
        return HttpRequest.newBuilder(URI.create(address)).timeout(Duration.ofSeconds(6)).build();
    }

    private static boolean causedBy(Throwable error, Class<?> expected) {
        for (Throwable cause = error; cause != null; cause = cause.getCause()) {
            if (expected.isInstance(cause)) {
                return true;
            }
        }
        return false;
    }

    public static void main(String[] args) throws Exception {
        String server = "http://127.0.0.1:" + args[0];
        HttpRequest shortBody = request(server + "/short");
        HttpClient client = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1)
                .followRedirects(HttpClient.Redirect.NORMAL).build();

        var retained = Path.of("retained.bin");
        var handler = BodyHandlers.ofFile(retained);
        var plain = client.send(shortBody, handler);
        System.out.println("retained " + (plain.body() == retained) + " " + new File("retained.bin").length());

        var truncated = Path.of("truncated.bin");
        OpenOption[] options = {WRITE, TRUNCATE_EXISTING};
        var truncate = BodyHandlers.ofFile(truncated, options);
        options[0] = READ;
        var clean = client.sendAsync(shortBody, truncate).join();
        System.out.println("truncate " + (clean.body() == truncated) + " " + new File("truncated.bin").length());

        var appended = Path.of("appended.bin");
        var redirect = client.send(request(server + "/redirect"), BodyHandlers.ofFile(appended, APPEND));
        System.out.println("redirect " + redirect.previousResponse().get().statusCode()
                + " " + (redirect.body() == appended) + " " + new File("appended.bin").length());

        var large = Path.of("large.bin");
        var downloaded = client.send(request(server + "/data"), info -> BodySubscribers.ofFile(large));
        System.out.println("large " + (downloaded.body() == large) + " " + new File("large.bin").length());

        var empty = client.send(request(server + "/empty"), BodyHandlers.ofFile(retained, new OpenOption[0]));
        System.out.println("empty " + empty.statusCode() + " " + (empty.body() == retained));
        var error = client.send(request(server + "/error"), BodyHandlers.ofFile(Path.of("error.bin")));
        System.out.println("error status " + error.statusCode() + " " + new File("error.bin").length());

        try {
            client.sendAsync(shortBody, BodyHandlers.ofFile(retained, CREATE_NEW, WRITE)).join();
            System.out.println("existing false");
        } catch (CompletionException failure) {
            System.out.println("existing " + causedBy(failure, FileAlreadyExistsException.class));
        }
        try {
            client.send(shortBody, BodyHandlers.ofFile(Path.of("missing.bin"), WRITE));
            System.out.println("missing false");
        } catch (IOException failure) {
            System.out.println("missing " + causedBy(failure, NoSuchFileException.class));
        }
        try {
            client.sendAsync(shortBody, BodyHandlers.ofFile(retained, new OpenOption[0])).join();
            System.out.println("read only false");
        } catch (CompletionException failure) {
            System.out.println("read only " + causedBy(failure, NonWritableChannelException.class));
        }
        try {
            client.sendAsync(request(server + "/broken"), BodyHandlers.ofFile(Path.of("broken.bin"))).join();
            System.out.println("interrupted false");
        } catch (CompletionException failure) {
            System.out.println("interrupted " + causedBy(failure, IOException.class));
        }

        try {
            BodyHandlers.ofFile(retained, READ);
            System.out.println("read false");
        } catch (IllegalArgumentException expected) {
            System.out.println("read true");
        }
        try {
            BodySubscribers.ofFile(retained, DELETE_ON_CLOSE);
            System.out.println("delete false");
        } catch (IllegalArgumentException expected) {
            System.out.println("delete true");
        }
        try {
            BodySubscribers.ofFile(retained, READ, null);
            System.out.println("null false");
        } catch (NullPointerException expected) {
            System.out.println("null true");
        }

        var directPath = Path.of("direct.bin");
        var direct = BodySubscribers.ofFile(directPath, CREATE_NEW, WRITE);
        var subscription = new Subscription();
        direct.onSubscribe(subscription);
        var buffer = ByteBuffer.wrap(new byte[]{0, 1, 2, 3, 4});
        buffer.position(1);
        buffer.limit(4);
        var readOnly = ByteBuffer.wrap(new byte[]{5, 6}).asReadOnlyBuffer();
        direct.onNext(List.of(buffer, readOnly));
        direct.onComplete();
        var duplicate = new Subscription();
        direct.onSubscribe(duplicate);
        System.out.println("direct " + (direct.getBody().toCompletableFuture().join() == directPath)
                + " " + subscription.demand + " " + duplicate.cancelled
                + " " + buffer.position() + " " + readOnly.position());

        var denied = BodySubscribers.ofFile(directPath, CREATE_NEW, WRITE);
        var rejected = new Subscription();
        denied.onSubscribe(rejected);
        try {
            denied.getBody().toCompletableFuture().join();
            System.out.println("direct failed false");
        } catch (CompletionException failure) {
            System.out.println("direct failed " + rejected.cancelled
                    + " " + causedBy(failure, FileAlreadyExistsException.class));
        }

        if (args.length > 1) {
            String h2 = "http://127.0.0.1:" + args[1];
            var target = Path.of("h2.bin");
            var h2Client = HttpClient.newHttpClient();
            var h2Body = h2Client.send(request(h2 + "/data"), BodyHandlers.ofFile(target));
            System.out.println("http2 " + h2Body.version() + " " + (h2Body.body() == target)
                    + " " + new File("h2.bin").length());
        }
    }
}
