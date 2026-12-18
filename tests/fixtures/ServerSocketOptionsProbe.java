import java.net.*;
import java.util.Set;
import static java.net.StandardSocketOptions.*;

public class ServerSocketOptionsProbe {
    private static void check(ServerSocket server) throws Exception {
        Set<SocketOption<?>> options = server.supportedOptions();
        System.out.println("quick " + options.contains(jdk.net.ExtendedSocketOptions.TCP_QUICKACK));
        System.out.println("cached " + (server.supportedOptions() == options));
        for (SocketOption<?> option : new SocketOption<?>[]{SO_RCVBUF, SO_REUSEADDR,
                SO_REUSEPORT, IP_TOS, SO_SNDBUF, TCP_NODELAY, SO_KEEPALIVE, SO_LINGER, SO_BROADCAST})
            System.out.println(option + " " + options.contains(option));
        try { options.remove(SO_RCVBUF); }
        catch (UnsupportedOperationException expected) { System.out.println("immutable"); }
        System.out.println("fluent " + (server == server.setOption(SO_REUSEADDR, false)));
        System.out.println("reuse " + server.getReuseAddress());
        server.setReuseAddress(true);
        System.out.println("reuse " + server.getOption(SO_REUSEADDR));
        server.setOption(SO_RCVBUF, 16384);
        System.out.println("buffer " + (server.getReceiveBufferSize() >= 16384));
    }
    @SuppressWarnings({"unchecked", "rawtypes"})
    private static void attempt(ServerSocket server, SocketOption key, Object value) {
        try {
            server.setOption(key, value);
            System.out.println("set " + key + " " + server.getOption(key));
        } catch (Exception e) { System.out.println(e.getClass().getName() + " " + e.getMessage()); }
    }
    public static void main(String[] args) throws Exception {
        ServerSocket server = new ServerSocket();
        check(server);
        attempt(server, SO_SNDBUF, 10);
        attempt(server, IP_TOS, 12);
        attempt(server, SO_RCVBUF, -1);
        attempt(server, SO_RCVBUF, "bad");
        attempt(server, SO_REUSEADDR, null);
        server.bind(new InetSocketAddress("127.0.0.1", 0));
        check(server);
        server.close();
        attempt(server, SO_REUSEADDR, true);
        attempt(server, null, null);
        try (Socket socket = new Socket()) {
            socket.setTrafficClass(16);
            System.out.println("typed " + socket.getOption(IP_TOS));
            socket.setOption(IP_TOS, 32);
            System.out.println("classic " + socket.getTrafficClass());
        }
    }
}
