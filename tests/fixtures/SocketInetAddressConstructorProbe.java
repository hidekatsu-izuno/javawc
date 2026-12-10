import java.net.BindException;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.ServerSocket;
import java.net.Socket;

public class SocketInetAddressConstructorProbe {
    private static void endpoint(String label, Socket client, Socket peer, InetAddress original) throws Exception {
        InetSocketAddress remote = (InetSocketAddress) client.getRemoteSocketAddress();
        System.out.println(label + ":" + (client.getInetAddress() == original) + ":"
                + (remote.getAddress() == original) + ":"
                + client.getInetAddress().getHostName() + ":"
                + client.getInetAddress().getHostAddress() + ":"
                + client.getLocalAddress().getHostAddress() + ":"
                + (client.getLocalPort() == peer.getPort()));
    }

    public static void main(String[] args) throws Exception {
        InetAddress remote = InetAddress.getByAddress("peer.invalid", new byte[] {127, 0, 0, 2});
        InetAddress local = InetAddress.getByAddress(new byte[] {127, 0, 0, 1});
        try (ServerSocket listener = new ServerSocket(0, 50, remote)) {
            int port = listener.getLocalPort();
            try (Socket client = new Socket(remote, port);
                 Socket peer = listener.accept()) {
                endpoint("two arguments", client, peer, remote);
            }
            try (Socket client = new Socket(remote, port, local, 0);
                 Socket peer = listener.accept()) {
                endpoint("local address", client, peer, remote);
            }
            try (Socket client = new Socket(remote, port, null, 0);
                 Socket peer = listener.accept()) {
                endpoint("wildcard", client, peer, remote);
            }
            try (Socket client = new Socket()) {
                client.connect(new InetSocketAddress(remote, port), 1000);
                try (Socket peer = listener.accept()) {
                    endpoint("connect", client, peer, remote);
                }
                client.close();
                System.out.println("after close:" + (client.getInetAddress() == remote));
            }
            try {
                new Socket(remote, port, remote, port).close();
            } catch (BindException expected) {
                System.out.println("address already in use");
            }
        }
        try {
            new Socket((InetAddress) null, -1).close();
        } catch (NullPointerException expected) {
            System.out.println("null address:" + expected.getMessage());
        }
        for (int port : new int[] {-1, 65536}) {
            try {
                new Socket(remote, port).close();
            } catch (IllegalArgumentException expected) {
                System.out.println(expected.getMessage());
            }
            try {
                new Socket(remote, 1, local, port).close();
            } catch (IllegalArgumentException expected) {
                System.out.println(expected.getMessage());
            }
        }
    }
}
