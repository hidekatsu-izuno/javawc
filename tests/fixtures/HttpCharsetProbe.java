import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpRequest.BodyPublishers;
import java.net.http.HttpResponse;
import java.net.http.HttpResponse.BodyHandlers;
import java.net.http.HttpResponse.BodySubscribers;
import java.nio.ByteBuffer;
import java.nio.charset.Charset;
import java.nio.charset.StandardCharsets;
import java.util.List;
import java.util.concurrent.CompletionException;
import java.util.concurrent.Flow;

public class HttpCharsetProbe {
    public static void main(String[] args) throws Exception {
        String base = args[0];
        HttpClient client = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1).build();
        Charset sjis = Charset.forName("Shift_JIS");
        String sample = "日本語";
        HttpRequest automatic = HttpRequest.newBuilder(URI.create(base + "/label"))
                .POST(BodyPublishers.ofString(sample, sjis)).build();
        HttpRequest explicit = HttpRequest.newBuilder(URI.create(base + "/override"))
                .POST(BodyPublishers.ofString(sample, sjis)).build();
        System.out.println(automatic.bodyPublisher().get().contentLength());
        System.out.println(BodyPublishers.ofString("", StandardCharsets.UTF_16).contentLength());
        String malformed = new String(new char[]{'\ud800'});
        System.out.println(BodyPublishers.ofString(malformed, StandardCharsets.UTF_8).contentLength());
        System.out.println(sample.equals(client.send(automatic, BodyHandlers.ofString()).body()));
        System.out.println(sample.equals(client.send(explicit, BodyHandlers.ofString(sjis)).body()));
        System.out.println(sample.equals(client.sendAsync(explicit, BodyHandlers.ofString(sjis)).join().body()));
        System.out.println(sample.equals(client.send(automatic, info -> BodyHandlers.ofString().apply(info)).body()));
        System.out.println(sample.equals(client.sendAsync(explicit, info -> BodySubscribers.ofString(sjis)).join().body()));
        HttpRequest replacement = HttpRequest.newBuilder(URI.create(base + "/replacement"))
                .POST(BodyPublishers.ofString(sample + "😀", sjis)).build();
        System.out.println(client.send(replacement, BodyHandlers.ofString(sjis)).body());

        HttpRequest binary = HttpRequest.newBuilder(URI.create(base + "/binary")).build();
        byte[] bytes = client.send(binary, info -> BodySubscribers.ofByteArray()).body();
        int sum = 0;
        for (byte value : bytes) sum += value & 255;
        System.out.println(bytes.length + "/" + sum);

        HttpRequest utf16 = HttpRequest.newBuilder(URI.create(base + "/utf16")).build();
        System.out.println(client.send(utf16, BodyHandlers.ofString()).body());
        HttpRequest fallback = HttpRequest.newBuilder(URI.create(base + "/fallback")).build();
        System.out.println(client.send(fallback, BodyHandlers.ofString()).body());

        HttpResponse.BodySubscriber<byte[]> subscriber = BodyHandlers.ofByteArray().apply(null);
        subscriber.onSubscribe(new Flow.Subscription() {
            public void request(long request) {}
            public void cancel() {}
        });
        ByteBuffer first = ByteBuffer.wrap(new byte[]{9, 1, 2, 9}, 1, 2).slice().asReadOnlyBuffer();
        ByteBuffer second = ByteBuffer.wrap(new byte[]{9, 3, 4}, 1, 2);
        subscriber.onNext(List.of(first, second));
        System.out.println(subscriber.getBody().toCompletableFuture().isDone());
        subscriber.onComplete();
        byte[] manual = subscriber.getBody().toCompletableFuture().join();
        for (byte value : manual) System.out.println(value);

        HttpResponse.BodySubscriber<String> failed = BodySubscribers.ofString(sjis);
        RuntimeException marker = new IllegalStateException("transport failed");
        failed.onError(marker);
        try {
            failed.getBody().toCompletableFuture().join();
        } catch (CompletionException error) {
            System.out.println(error.getCause() == marker);
        }
        try {
            BodyPublishers.ofString("", null);
        } catch (NullPointerException expected) {
            System.out.println("null request charset");
        }
        try {
            BodyHandlers.ofString(null);
        } catch (NullPointerException expected) {
            System.out.println("null handler charset");
        }
        try {
            BodySubscribers.ofString(null);
        } catch (NullPointerException expected) {
            System.out.println("null subscriber charset");
        }
    }
}
