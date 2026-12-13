import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpRequest.BodyPublishers;
import java.net.http.HttpResponse.BodyHandlers;
import java.time.Duration;
import java.util.Arrays;

public class HttpByteUploadProbe {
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
    }
}
