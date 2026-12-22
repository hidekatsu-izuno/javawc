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
        try (InputStream body = response.body()) {
            if (!new String(body.readNBytes(7), StandardCharsets.US_ASCII).equals("partial"))
                throw new AssertionError("missing prefix");
            Thread reader = Thread.currentThread();
            Thread interrupter = new Thread(() -> {
                try { Thread.sleep(50); } catch (InterruptedException e) { throw new AssertionError(e); }
                reader.interrupt();
            });
            interrupter.start();
            failedRead(body);
            interrupter.join();
            failedRead(body);
        }
        var text = HttpResponse.BodyHandlers.ofString();
        String reset = control.send(request(base, "check"), text).body();
        var again = client.send(request(base, "again"), text);
        System.out.println(async + " reset=" + reset + " " + again.version() + " " + again.body());
    }

    public static void main(String[] args) throws Exception {
        var control = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1).build();
        String origin = (args.length > 1 ? "https" : "http") + "://127.0.0.1:" + args[0];
        checkStream(control, origin + "/stream-sync/", false);
        checkStream(control, origin + "/stream-async/", true);
    }
}
