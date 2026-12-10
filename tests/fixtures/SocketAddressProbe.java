import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.net.SocketAddress;

public final class SocketAddressProbe {
    public static void main(String[] args) throws Exception {
        String bindHost = args.length == 0 ? "127.0.0.1" : "::1";
        String clientHost = args.length == 0 ? "localhost" : "::1";
        try (ServerSocket listener = new ServerSocket(); Socket unconnected = new Socket()) {
            System.out.println("unconnected=" + address(unconnected.getInetAddress()) + "/"
                + address(unconnected.getLocalAddress()) + "/" + unconnected.getPort() + "/"
                + unconnected.getLocalPort() + "/" + (unconnected.getRemoteSocketAddress() == null) + "/"
                + (unconnected.getLocalSocketAddress() == null));
            System.out.println("unbound=" + address(listener.getInetAddress()) + "/"
                + listener.getLocalPort() + "/" + (listener.getLocalSocketAddress() == null));
            listener.bind(new InetSocketAddress(bindHost, 0));
            int port = listener.getLocalPort();
            System.out.println("listening=" + address(listener.getInetAddress()) + "/"
                + endpoint(listener.getLocalSocketAddress(), port));
            try (Socket client = new Socket(clientHost, port); Socket accepted = listener.accept()) {
                int clientPort = client.getLocalPort();
                System.out.println("client=" + address(client.getInetAddress()) + "/"
                    + client.getInetAddress().getAddress().length + "/" + client.getInetAddress() + "/"
                    + endpoint(client.getRemoteSocketAddress(), port) + "/"
                    + endpoint(client.getLocalSocketAddress(), clientPort));
                System.out.println("accepted=" + address(accepted.getInetAddress()) + "/"
                    + endpoint(accepted.getRemoteSocketAddress(), clientPort) + "/"
                    + endpoint(accepted.getLocalSocketAddress(), port));
                client.getOutputStream().write(42);
                System.out.println("traffic=" + accepted.getInputStream().read());
                client.close();
                System.out.println("closed-client=" + client.isConnected() + "/" + client.isBound() + "/"
                    + address(client.getInetAddress()) + "/" + address(client.getLocalAddress()) + "/"
                    + endpoint(client.getRemoteSocketAddress(), port) + "/"
                    + endpoint(client.getLocalSocketAddress(), clientPort));
            }
            listener.close();
            System.out.println("closed-listener=" + listener.isBound() + "/" + address(listener.getInetAddress())
                + "/" + endpoint(listener.getLocalSocketAddress(), port));
        }
    }

    private static String address(InetAddress value) {
        return value == null ? "null" : value.getHostAddress();
    }

    private static String endpoint(SocketAddress value, int expectedPort) {
        InetSocketAddress address = (InetSocketAddress) value;
        return address(address.getAddress()) + ":" + (address.getPort() == expectedPort);
    }
}
