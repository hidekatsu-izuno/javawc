import java.net.*;

public class SocketBindProbe {
    private static void rejected(Socket socket, SocketAddress address) throws Exception {
        try { socket.bind(address); throw new AssertionError("bind succeeded"); }
        catch (SocketException | IllegalArgumentException e) {
            System.out.println(e.getClass().getName() + "/" + e.getMessage());
        }
    }
    public static void main(String[] args) throws Exception {
        InetAddress loop = InetAddress.getByAddress(new byte[]{127,0,0,1});
        Socket socket = new Socket();
        rejected(socket, InetSocketAddress.createUnresolved("example.invalid", 80));
        socket.bind(new InetSocketAddress(loop, 0));
        int port = socket.getLocalPort();
        System.out.println(socket.isBound() + "/" + socket.isConnected() + "/" + (port > 0)
                + "/" + socket.getLocalSocketAddress().equals(new InetSocketAddress(loop, port)));
        rejected(socket, null);
        try (Socket duplicate = new Socket()) {
            try { duplicate.bind(new InetSocketAddress(loop, port)); throw new AssertionError("port not reserved"); }
            catch (BindException expected) { System.out.println("reserved"); }
        }
        socket.setTcpNoDelay(true);
        try (ServerSocket listener = new ServerSocket(0, 1, loop)) {
            socket.connect(new InetSocketAddress(loop, listener.getLocalPort()));
            try (Socket peer = listener.accept()) {
                System.out.println(socket.getTcpNoDelay() + "/" + (port == peer.getPort()) + "/"
                        + (port == socket.getLocalPort()) + "/" + socket.isConnected());
                peer.getOutputStream().write(123);
                System.out.println(socket.getInputStream().read());
            }
        }
        socket.close();
        rejected(socket, null);
        Socket wildcard = new Socket();
        wildcard.bind(null);
        int assigned = wildcard.getLocalPort();
        System.out.println(wildcard.getLocalAddress().isAnyLocalAddress() + "/" + (assigned > 0));
        wildcard.close();
        System.out.println(wildcard.isBound() + "/" + (wildcard.getLocalPort() == assigned));
    }
}
