import java.io.IOException;
import java.io.InputStream;
import java.net.http.HttpClient;
import java.net.http.HttpResponse;
import java.nio.charset.StandardCharsets;

public class Http2StreamInterruptProbe extends Http2CancelProbe {
    static void failedRead(InputStream stream) throws Exception {
        try {
            throw new AssertionError("unexpected byte " + stream.read());
        } catch (IOException error) {
            System.out.println(error + " cause=" + error.getCause() + " interrupted=" + Thread.interrupted());
            if (error.getCause() != null && error.getCause().getCause() != null)
                System.out.println("nested=" + error.getCause().getCause());
        }
    }

    static void checkStream(HttpClient control, String base, boolean async) throws Exception {
        var client = connect(control, base);
        var handler = HttpResponse.BodyHandlers.ofInputStream();
        var request = request(base, "wait");
        var response = async ? client.sendAsync(request, handler).join() : client.send(request, handler);
        boolean retry = Runtime.version().feature() < 21;
        String[] reset = new String[1];
        var text = HttpResponse.BodyHandlers.ofString();
        try (InputStream body = response.body()) {
            byte[] prefix = new byte[7];
            if (body.readNBytes(prefix, 0, 7) != 7 || !new String(prefix, StandardCharsets.US_ASCII).equals("partial"))
                throw new AssertionError("missing prefix");
            Thread reader = Thread.currentThread();
            Thread interrupter = new Thread(() -> {
                try { Thread.sleep(50); } catch (InterruptedException e) { throw new AssertionError(e); }
                reader.interrupt();
                if (retry) {
                    try {
                        reset[0] = control.send(request(base, "check"), text).body();
                    } catch (Exception e) { throw new AssertionError(e); }
                }
            });
            interrupter.start();
            if (retry) {
                String tail = new String(body.readAllBytes(), StandardCharsets.US_ASCII);
                if (!tail.equals("final") || Thread.interrupted()) throw new AssertionError("expected retry");
            } else {
                failedRead(body);
            }
            interrupter.join();
            if (!retry) failedRead(body);
        }
        if (!retry) reset[0] = control.send(request(base, "check"), text).body();
        var again = client.send(request(base, "again"), text);
        System.out.println(async + " reset=" + reset[0] + " " + again.version() + " " + again.body());
    }

    public static void main(String[] args) throws Exception {
        var control = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1).build();
        String origin = (args.length > 1 ? "https" : "http") + "://127.0.0.1:" + args[0];
        checkStream(control, origin + "/stream-sync/", false);
        checkStream(control, origin + "/stream-async/", true);
    }
}
