import java.io.InputStream;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.ByteBuffer;
import java.time.Duration;
import java.util.List;
import java.util.concurrent.Flow;

public class HttpChunkControlProbe {
    private static String chain(Throwable failure) {
        StringBuilder result = new StringBuilder();
        do {
            if (result.length() != 0) {
                result.append(" -> ");
            }
            result.append(failure.getClass().getSimpleName()).append('[')
                    .append(failure.getMessage()).append(']');
            Throwable cause = failure.getCause();
            if (cause != null && cause.getClass() == failure.getClass()
                    && java.util.Objects.equals(cause.getMessage(), failure.getMessage())) {
                result.append("{wrapper}");
            }
            failure = cause;
        } while (failure != null);
        return result.toString();
    }

    private static final class Observer implements Flow.Subscriber<List<ByteBuffer>> {
        int bytes;
        String end;
        public void onSubscribe(Flow.Subscription subscription) {
            subscription.request(Long.MAX_VALUE);
        }
        public void onNext(List<ByteBuffer> chunks) {
            for (ByteBuffer chunk : chunks) bytes += chunk.remaining();
        }
        public void onError(Throwable failure) { end = chain(failure); }
        public void onComplete() { end = "complete"; }
    }

    public static void main(String[] args) throws Exception {
        URI base = URI.create(args[0]);
        HttpClient client = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1)
                .connectTimeout(Duration.ofSeconds(3)).build();
        for (String test : args[1].split(",")) {
            HttpRequest request = HttpRequest.newBuilder(base.resolve("/" + test))
                    .timeout(Duration.ofSeconds(5)).GET().build();
            if (test.endsWith("-stream")) {
                try (InputStream body = client.send(request, HttpResponse.BodyHandlers.ofInputStream()).body()) {
                    int delivered = 0;
                    try {
                        while (body.read() >= 0) delivered++;
                        System.out.println(test + " " + delivered + " complete");
                    } catch (Exception failure) {
                        System.out.println(test + " " + delivered + " " + chain(failure));
                    }
                }
                continue;
            }
            Observer observer = null;
            try {
                if (test.endsWith("-readall")) {
                    try (InputStream body = client.send(request, HttpResponse.BodyHandlers.ofInputStream()).body()) {
                        System.out.println(test + " " + body.readAllBytes().length);
                    }
                } else if (test.endsWith("-discard")) {
                    client.send(request, HttpResponse.BodyHandlers.discarding());
                    System.out.println(test + " complete");
                } else if (test.endsWith("-async")) {
                    String body = client.sendAsync(request, HttpResponse.BodyHandlers.ofString()).join().body();
                    System.out.println(test + " " + body);
                } else if (test.endsWith("-flow")) {
                    observer = new Observer();
                    client.send(request, HttpResponse.BodyHandlers.fromSubscriber(observer));
                    System.out.println(test + " " + observer.end + " " + observer.bytes);
                } else {
                    String body = client.send(request, HttpResponse.BodyHandlers.ofString()).body();
                    System.out.println(test + " " + body);
                }
            } catch (Exception failure) {
                System.out.println(test + " " + chain(failure)
                        + (observer == null ? "" : " callback=" + observer.end + " bytes=" + observer.bytes));
            }
        }
    }
}
