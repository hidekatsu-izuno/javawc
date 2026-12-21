import java.net.SocketOption;
import java.nio.channels.NetworkChannel;
import java.nio.channels.ServerSocketChannel;
import java.nio.channels.SocketChannel;
import static java.net.StandardSocketOptions.*;

public class NioOptionsProbe {
    interface Action { void run() throws Exception; }

    static void failure(Action action) throws Exception {
        try {
            action.run();
            throw new AssertionError();
        } catch (RuntimeException | java.io.IOException expected) {
            System.out.println(expected.getClass().getSimpleName());
        }
    }

    @SuppressWarnings({"unchecked", "rawtypes"})
    public static void main(String[] args) throws Exception {
        try (ServerSocketChannel listener = ServerSocketChannel.open();
             SocketChannel client = SocketChannel.open()) {
            NetworkChannel net = client;
            NetworkChannel server = listener;
            System.out.println(client.supportedOptions().contains(TCP_NODELAY));
            System.out.println(listener.supportedOptions().contains(TCP_NODELAY));
            System.out.println(server.setOption(SO_REUSEADDR, false) == listener);
            System.out.println(net.setOption(SO_KEEPALIVE, true) == client);
            System.out.println(client.getOption(SO_KEEPALIVE));
            System.out.println(listener.getOption(SO_REUSEADDR));
            System.out.println(listener.setOption(SO_RCVBUF, 16384) == listener);
            System.out.println(client.setOption(TCP_NODELAY, true).getOption(TCP_NODELAY));
            System.out.println(client.setOption(SO_LINGER, 5).getOption(SO_LINGER));
            System.out.println(client.setOption(SO_LINGER, -4).getOption(SO_LINGER));
            failure(() -> listener.setOption(SO_BROADCAST, true));
            failure(() -> net.getOption(null));
            failure(() -> client.setOption((SocketOption) SO_SNDBUF, true));
            failure(() -> client.setOption(SO_SNDBUF, -2));
            failure(() -> client.setOption(SO_SNDBUF, null));
            failure(() -> net.supportedOptions().clear());
            client.close();
            failure(() -> client.getOption(SO_KEEPALIVE));
        }
    }
}
