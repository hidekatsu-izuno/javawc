import java.io.IOException;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;

public class UrlConnectionStreamingProbe {
    public static void main(String[] args) throws Exception {
        String address = args[0];
        HttpURLConnection fixed = open(address + "/fixed");
        fixed.setRequestMethod("PUT");
        fixed.setReadTimeout(300);
        fixed.setFixedLengthStreamingMode(4L);
        try (OutputStream stream = fixed.getOutputStream()) {
            stream.write(new byte[] {'a', 'b'});
            stream.flush();
            HttpURLConnection progress = open(address + "/seen");
            progress.setDoOutput(false);
            System.out.println("firstBytes=" + progress.getHeaderField("X-Echo"));
            progress.disconnect();
            Thread.sleep(650);
            stream.write(new byte[] {0, 'c', 'd', 0}, 1, 2);
        }
        System.out.println("fixed=" + fixed.getResponseCode() + "/" + fixed.getHeaderField("X-Echo"));
        check("fixedPostResponse", () -> fixed.getOutputStream().write('x'));
        fixed.disconnect();

        HttpURLConnection chunked = open(address + "/chunked");
        chunked.setChunkedStreamingMode(10);
        OutputStream chunks = chunked.getOutputStream();
        check("chunkAlreadyConnected", () -> chunked.setChunkedStreamingMode(12));
        chunks.write(new byte[] {'a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i', 'j', 'k', 'l'});
        chunks.flush();
        chunks.write('m');
        chunks.close();
        check("chunkPostClose", () -> chunks.write('n'));
        System.out.println("chunked=" + chunked.getResponseCode() + "/" + chunked.getHeaderField("X-Echo"));
        chunked.disconnect();

        HttpURLConnection empty = open(address + "/empty");
        empty.setFixedLengthStreamingMode(0);
        System.out.println("empty=" + empty.getResponseCode() + "/" + empty.getHeaderField("X-Echo"));
        empty.disconnect();

        HttpURLConnection shortRequest = open(address + "/short");
        shortRequest.setFixedLengthStreamingMode(2L);
        OutputStream shortStream = shortRequest.getOutputStream();
        shortStream.write('a');
        check("shortClose", shortStream::close);
        check("shortRead", shortRequest::getResponseCode);
        shortRequest.disconnect();

        HttpURLConnection over = open(address + "/over");
        over.setFixedLengthStreamingMode(2);
        OutputStream overStream = over.getOutputStream();
        check("overWrite", () -> overStream.write(new byte[] {'a', 'b', 'c'}));
        check("overClose", overStream::close);
        over.disconnect();

        HttpURLConnection length = open(address);
        check("negative", () -> length.setFixedLengthStreamingMode(-1));
        length.setFixedLengthStreamingMode(4);
        check("conflictChunk", () -> length.setChunkedStreamingMode(4));
        HttpURLConnection chunk = open(address);
        chunk.setChunkedStreamingMode(0);
        check("conflictFixed", () -> chunk.setFixedLengthStreamingMode(8L));
    }

    private static HttpURLConnection open(String address) throws Exception {
        HttpURLConnection connection = (HttpURLConnection) new URL(address).openConnection();
        connection.setDoOutput(true);
        connection.setReadTimeout(4000);
        return connection;
    }

    private static void check(String name, Operation operation) {
        try {
            operation.run();
        } catch (IOException | RuntimeException expected) {
            System.out.println(name + "=" + expected.getClass().getSimpleName() + "/" + expected.getMessage());
        }
    }

    private interface Operation {
        void run() throws IOException;
    }
}
