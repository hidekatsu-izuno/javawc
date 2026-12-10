import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.net.ServerSocket;
import java.net.Socket;
import java.net.SocketOption;
import java.net.StandardSocketOptions;
import java.util.Set;

public class SocketGenericOptionsProbe {
    private static Method setter;
    private static Method getter;
    private static Method supported;

    private static Object get(Socket socket, SocketOption<?> option) throws Exception {
        return getter.invoke(socket, option);
    }

    private static Object set(Socket socket, SocketOption<?> option, Object value) throws Exception {
        return setter.invoke(socket, option, value);
    }

    private static void failure(Socket socket, SocketOption<?> option, Object value) throws Exception {
        try {
            set(socket, option, value);
            System.out.println("accepted");
        } catch (InvocationTargetException ex) {
            Throwable cause = ex.getCause();
            System.out.println(cause.getClass().getSimpleName() + ":" + cause.getMessage());
        }
    }

    public static void main(String[] args) throws Exception {
        try {
            setter = Socket.class.getMethod("setOption", SocketOption.class, Object.class);
            getter = Socket.class.getMethod("getOption", SocketOption.class);
            supported = Socket.class.getMethod("supportedOptions");
        } catch (NoSuchMethodException oldRelease) {
            System.out.println("Java 8");
            return;
        }
        Class<?> extended = Class.forName("jdk.net.ExtendedSocketOptions");
        SocketOption<?> quick = (SocketOption<?>) extended.getField("TCP_QUICKACK").get(null);
        System.out.println(quick.name() + ":" + quick.type().getSimpleName());
        Socket socket = new Socket();
        @SuppressWarnings("unchecked")
        Set<SocketOption<?>> options = (Set<SocketOption<?>>) supported.invoke(socket);
        System.out.println("options:" + options.contains(quick) + ':'
                + options.contains(StandardSocketOptions.IP_TOS) + ':'
                + options.contains(StandardSocketOptions.SO_REUSEADDR) + ':'
                + options.contains(StandardSocketOptions.SO_BROADCAST));
        System.out.println("cached:" + (options == supported.invoke(socket)));
        try {
            options.remove(quick);
        } catch (UnsupportedOperationException expected) {
            System.out.println("read only");
        }
        System.out.println("fluent:" + (socket == set(socket, StandardSocketOptions.TCP_NODELAY, true)));
        System.out.println("nodelay:" + socket.getTcpNoDelay());
        socket.setKeepAlive(true);
        System.out.println("keepalive:" + get(socket, StandardSocketOptions.SO_KEEPALIVE));
        set(socket, StandardSocketOptions.SO_REUSEADDR, true);
        System.out.println("reuse:" + socket.getReuseAddress());
        set(socket, StandardSocketOptions.SO_RCVBUF, 16384);
        System.out.println("buffer:" + (socket.getReceiveBufferSize() >= 16384));
        set(socket, StandardSocketOptions.SO_LINGER, 9);
        System.out.println("linger:" + socket.getSoLinger());
        set(socket, StandardSocketOptions.IP_TOS, 16);
        System.out.println("traffic:" + get(socket, StandardSocketOptions.IP_TOS));
        set(socket, quick, false);
        System.out.println("quick disabled:" + get(socket, quick));
        set(socket, quick, true);
        System.out.println("quick enabled:" + get(socket, quick));
        failure(socket, StandardSocketOptions.SO_BROADCAST, true);
        failure(socket, StandardSocketOptions.SO_RCVBUF, -1);
        failure(socket, StandardSocketOptions.SO_RCVBUF, "invalid");
        failure(socket, StandardSocketOptions.SO_RCVBUF, null);
        failure(socket, StandardSocketOptions.IP_TOS, 300);
        socket.close();
        failure(socket, null, null);
        failure(socket, quick, true);
        System.out.println("still cached:" + (options == supported.invoke(socket)));

        try (ServerSocket server = new ServerSocket(0);
             Socket client = new Socket("127.0.0.1", server.getLocalPort());
             Socket peer = server.accept()) {
            set(client, quick, true);
            set(peer, quick, false);
            System.out.println("connected:" + get(client, quick) + ':' + get(peer, quick));
        }
    }
}
