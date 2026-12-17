import java.net.InetAddress;
import java.net.http.HttpClient;

public class HttpBoundSocketBuffersProbe {
    public static void main(String[] args) throws Exception {
        HttpSocketBuffersProbe.main(args);
        System.setProperty("jdk.httpclient.receiveBufferSize", "32768");
        System.setProperty("jdk.httpclient.sendBufferSize", "32768");
        HttpClient bound = HttpClient.newBuilder().proxy(HttpClient.Builder.NO_PROXY)
                .localAddress(InetAddress.getByName("127.0.0.2")).build();
        HttpSocketBuffersProbe.send(bound, "http://127.0.0.1:" + args[0] + "/bound", false);
        HttpSocketBuffersProbe.send(bound, "https://127.0.0.1:" + args[1] + "/bound", true);
    }
}
