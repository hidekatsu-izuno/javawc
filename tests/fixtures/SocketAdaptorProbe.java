import java.io.InputStream;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.nio.ByteBuffer;
import java.nio.channels.ServerSocketChannel;
import java.nio.channels.SocketChannel;

public class SocketAdaptorProbe {
    interface Operation {
        void run() throws Exception;
    }

    static void check(String label, Operation operation) throws Exception {
        try {
            operation.run();
            System.out.println(label + "=ok");
        } catch (Exception expected) {
            System.out.println(label + "=" + expected.getClass().getSimpleName());
        }
    }

    public static void main(String[] args) throws Exception {
        InetAddress loopback = InetAddress.getByAddress(new byte[] {127, 0, 0, 1});
        try (Socket a = new Socket(); ServerSocket b = new ServerSocket()) {
            System.out.println("ordinary=" + (a.getChannel() == null) + "," + (b.getChannel() == null));
        }
        try (ServerSocketChannel server = ServerSocketChannel.open(); SocketChannel client = SocketChannel.open()) {
            Socket socket = client.socket();
            ServerSocket listener = server.socket();
            System.out.println("fresh=" + socket.getPort() + "," + socket.getLocalPort()
                    + "," + socket.getLocalAddress().getHostAddress() + "," + socket.getInetAddress()
                    + "," + listener.getLocalPort());
            check("unconnected-input", socket::getInputStream);
            check("unbound-accept", listener::accept);
            listener.bind(new InetSocketAddress(loopback, 0), 16);
            listener.setSoTimeout(4);
            check("accept-timeout", listener::accept);
            socket.connect(listener.getLocalSocketAddress(), 1000);
            try (Socket peer = listener.accept()) {
                SocketChannel accepted = peer.getChannel();
                System.out.println("identity=" + (client.socket() == socket) + "," + (accepted.socket() == peer)
                        + "," + (server.socket() == listener) + "," + (socket.getInputStream() == socket.getInputStream())
                        + "," + (socket.getOutputStream() == socket.getOutputStream()));
                System.out.println("peers=" + (socket.getPort() == listener.getLocalPort())
                        + "," + (socket.getLocalPort() == peer.getPort())
                        + "," + socket.getInetAddress().getHostAddress()
                        + "," + listener.getInetAddress().getHostAddress());
                InputStream input = socket.getInputStream();
                socket.setSoTimeout(4);
                check("read-timeout", input::read);
                peer.getOutputStream().write(new byte[] {7, 8, 9});
                byte[] bytes = new byte[2];
                int used = 0;
                while (used < bytes.length) used += input.read(bytes, used, bytes.length - used);
                System.out.println("socket-read=" + bytes[0] + "," + bytes[1]);
                ByteBuffer last = ByteBuffer.allocate(1);
                while (last.hasRemaining()) client.read(last);
                System.out.println("channel-read=" + last.get(0));
                client.configureBlocking(false);
                check("nonblocking-get", socket::getInputStream);
                check("nonblocking-read", input::read);
                check("nonblocking-write", () -> socket.getOutputStream().write(3));
                listener.setSoTimeout(0);
                server.configureBlocking(false);
                check("nonblocking-accept", listener::accept);
                client.configureBlocking(true);
                socket.shutdownInput();
                check("input-shutdown", socket::getInputStream);
                socket.shutdownOutput();
                check("output-shutdown", socket::getOutputStream);
                int localPort = socket.getLocalPort();
                socket.close();
                System.out.println("closed=" + socket.isBound() + "," + socket.isConnected()
                        + "," + socket.isClosed() + "," + socket.isInputShutdown()
                        + "," + socket.isOutputShutdown() + "," + (socket.getLocalPort() == localPort)
                        + "," + (socket.getRemoteSocketAddress() != null) + "," + socket.getLocalAddress().getHostAddress()
                        + "," + (socket.getLocalSocketAddress() != null) + "," + client.isOpen());
                check("closed-get-timeout", socket::getSoTimeout);
                check("closed-set-timeout", () -> socket.setSoTimeout(8));
                int listeningPort = listener.getLocalPort();
                server.close();
                System.out.println("listener-closed=" + listener.isBound() + "," + listener.isClosed()
                        + "," + (listener.getLocalPort() == listeningPort) + "," + (listener.getLocalSocketAddress() != null));
            }
        }
    }
}
