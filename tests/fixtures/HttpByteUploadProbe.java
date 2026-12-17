import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpRequest.BodyPublishers;
import java.net.http.HttpResponse.BodyHandlers;
import java.nio.charset.Charset;
import java.nio.charset.StandardCharsets;
import java.time.Duration;
import java.util.Arrays;

public class HttpByteUploadProbe {
    static void sendText(HttpClient client, URI endpoint, String text, Charset charset) throws Exception {
        var body = charset == null ? BodyPublishers.ofString(text) : BodyPublishers.ofString(text, charset);
        byte[] expected = text.getBytes(charset == null ? StandardCharsets.UTF_8 : charset);
        if (body.contentLength() != expected.length) throw new AssertionError("publisher length");
        byte[] prefix = ("PATCH/" + expected.length + "/").getBytes(StandardCharsets.US_ASCII);
        var request = HttpRequest.newBuilder(endpoint).timeout(Duration.ofSeconds(10))
                .method("PATCH", body).build();
        for (int i = 0; i < 2; i++) {
            byte[] reply = i == 0 ? client.send(request, BodyHandlers.ofByteArray()).body()
                    : client.sendAsync(request, BodyHandlers.ofByteArray()).join().body();
            if (reply.length != prefix.length + expected.length
                    || !Arrays.equals(prefix, 0, prefix.length, reply, 0, prefix.length)
                    || !Arrays.equals(expected, 0, expected.length, reply, prefix.length, reply.length)) {
                throw new AssertionError("wire length or content mismatch");
            }
            System.out.println(body.contentLength() + "/" + Arrays.hashCode(reply));
        }
    }

    public static void main(String[] args) throws Exception {
        var client = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1)
                .proxy(HttpClient.Builder.NO_PROXY).build();
        byte[] source = new byte[32775];
        for (int i = 0; i < source.length; i++) source[i] = (byte) (i * 31);
        var bytes = BodyPublishers.ofByteArray(source, 2, 32769);
        // Route the body through Flow, including the host's request callbacks.
        var publisher = BodyPublishers.fromPublisher(bytes, bytes.contentLength());
        var request = HttpRequest.newBuilder(URI.create("http://127.0.0.1:" + args[0] + "/bytes"))
                .timeout(Duration.ofSeconds(10)).POST(publisher).build();
        for (int i = 0; i < 2; i++) {
            source[2]++;
            byte[] reply = i == 0 ? client.send(request, BodyHandlers.ofByteArray()).body()
                    : client.sendAsync(request, BodyHandlers.ofByteArray()).join().body();
            int prefix = "/bytes/None/".length();
            if (!Arrays.equals(source, 2, 32771, reply, prefix, reply.length)) {
                throw new AssertionError("upload mismatch");
            }
            System.out.println(reply.length + " " + reply[prefix]);
        }
        URI endpoint = request.uri();
        String text = "A\u0000\u00e9\u65e5\ud83d\ude00\ud800X\udc00";
        sendText(client, endpoint, "", null);
        sendText(client, endpoint, text, null);
        sendText(client, endpoint, text, StandardCharsets.ISO_8859_1);
        sendText(client, endpoint, text, StandardCharsets.UTF_16);
        sendText(client, endpoint, "a".repeat(16383) + "\ud83d\ude00" + text.repeat(2048), null);
    }
}
