import java.io.IOException;
import java.net.*;
import javax.net.*;

public class PlainSocketFactoryProbe {
    static class Client extends SocketFactory {
        public Socket createSocket(String host, int port) { return null; }
        public Socket createSocket(String host, int port, InetAddress local, int n) { return null; }
        public Socket createSocket(InetAddress host, int port) { return null; }
        public Socket createSocket(InetAddress host, int port, InetAddress local, int n) { return null; }
    }
    static class Server extends ServerSocketFactory {
        public ServerSocket createServerSocket(int port) { return null; }
        public ServerSocket createServerSocket(int port, int backlog) { return null; }
        public ServerSocket createServerSocket(int port, int backlog, InetAddress local) { return null; }
    }
    static void exchange(ServerSocket listener, Socket client) throws IOException {
        try (Socket socket = client; Socket peer = listener.accept()) {
            peer.setSoTimeout(3000);
            socket.getOutputStream().write(77);
            System.out.println(peer.getInputStream().read() + "/" + (peer.getPort() == socket.getLocalPort()));
        }
    }
    public static void main(String[] args) throws Exception {
        InetAddress loop = InetAddress.getByName("127.0.0.1");
        ServerSocketFactory servers = ServerSocketFactory.getDefault();
        SocketFactory sockets = SocketFactory.getDefault();
        System.out.println(servers == ServerSocketFactory.getDefault());
        System.out.println(sockets == SocketFactory.getDefault());
        try (Socket s = sockets.createSocket(); ServerSocket t = servers.createServerSocket()) {
            System.out.println(s.isConnected() + "/" + t.isBound());
        }
        try (ServerSocket listener = servers.createServerSocket(0, 2, loop)) {
            listener.setSoTimeout(3000);
            int port = listener.getLocalPort();
            exchange(listener, sockets.createSocket("127.0.0.1", port));
            exchange(listener, sockets.createSocket(loop, port));
            exchange(listener, sockets.createSocket("127.0.0.1", port, loop, 0));
            exchange(listener, sockets.createSocket(loop, port, loop, 0));
        }
        try (ServerSocket a = servers.createServerSocket(0);
             ServerSocket b = servers.createServerSocket(0, 1)) {
            System.out.println(a.isBound() + "/" + b.isBound());
        }
        try { new Client().createSocket(); throw new AssertionError(); }
        catch (SocketException e) { System.out.println(e.getMessage() + "/" + (e.getCause() instanceof UnsupportedOperationException)); }
        try { new Server().createServerSocket(); throw new AssertionError(); }
        catch (SocketException e) { System.out.println(e.getMessage()); }
    }
}
