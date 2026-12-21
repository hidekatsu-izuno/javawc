import java.io.IOException;
import java.net.*;
import java.net.http.*;
import java.nio.channels.*;
import java.nio.file.*;

public class GuestAccessProbe {
    static void check(boolean condition, String label) {
        if (!condition) throw new AssertionError(label);
        System.out.println(label);
    }

    static void connect(int port, boolean family, boolean expected) {
        boolean connected = false;
        try (SocketChannel channel = family ? SocketChannel.open(StandardProtocolFamily.INET)
                                            : SocketChannel.open()) {
            connected = channel.connect(new InetSocketAddress("127.0.0.1", port));
        } catch (IOException denied) {}
        check(connected == expected, family ? "WASI TCP" : "native TCP");
    }

    static void http(int port, String mode, boolean expected) throws InterruptedException {
        boolean ok = false;
        HttpRequest request = HttpRequest.newBuilder(URI.create("http://127.0.0.1:" + port + "/" + mode)).build();
        try {
            HttpResponse<String> response = HttpClient.newHttpClient()
                    .send(request, HttpResponse.BodyHandlers.ofString());
            ok = response.statusCode() == 200;
        } catch (IOException denied) {}
        check(ok == expected, "HTTP");
    }

    public static void main(String[] args) throws Exception {
        String mode = args[0];
        boolean full = mode.equals("full");
        boolean listed = mode.equals("listed");
        boolean netOnly = mode.equals("netOnly");
        System.out.println(mode);
        check((full || netOnly) == "private".equals(System.getenv("HOST_ONLY")), "host environment");
        check(listed == "visible".equals(System.getenv("GUEST_ONLY")), "explicit environment");
        check(!listed || "shared".equals(System.getenv("SHARED")), "inherited by name");
        check(Files.exists(Paths.get(args[1])) == (full || netOnly), "host file");
        if (listed) {
            check(!Files.exists(Paths.get("/data/outside")), "symlink escape blocked");
            check(Files.readString(Paths.get("/data/input")).equals("visible"), "first mount");
            check(Files.readString(Paths.get("/other/input")).equals("second"), "second mount");
        }
        int first = Integer.parseInt(args[2]);
        int second = Integer.parseInt(args[3]);
        int third = Integer.parseInt(args[4]);
        boolean access = full || listed;
        connect(first, false, access);
        connect(first, true, access);
        connect(third, false, full);
        connect(third, true, full);
        boolean bound = false;
        try (DatagramChannel c = DatagramChannel.open()) {
            c.bind(new InetSocketAddress("127.0.0.1", 0));
            bound = true;
        } catch (IOException denied) {}
        check(bound == full, "UDP bind");
        bound = false;
        try (ServerSocket server = new ServerSocket(0, 1, InetAddress.getByName("127.0.0.1"))) {
            bound = true;
        } catch (IOException denied) {}
        check(bound == full, "listener");
        http(second, mode, access);
        http(third, mode, full);
    }
}
