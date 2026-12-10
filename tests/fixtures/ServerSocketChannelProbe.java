import java.io.IOException;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.nio.ByteBuffer;
import java.nio.channels.NetworkChannel;
import java.nio.channels.ServerSocketChannel;
import java.nio.channels.SocketChannel;

public class ServerSocketChannelProbe {
    interface Operation {
        void run() throws Exception;
    }

    static void failure(String label, Operation operation) throws Exception {
        try {
            operation.run();
            throw new AssertionError(label);
        } catch (IOException | IllegalStateException | IllegalArgumentException expected) {
            System.out.println(label + "=" + expected.getClass().getSimpleName());
        }
    }

    static void exchange(SocketChannel client, SocketChannel accepted, InetSocketAddress server) throws IOException {
        InetSocketAddress left = (InetSocketAddress) accepted.getLocalAddress();
        InetSocketAddress right = (InetSocketAddress) accepted.getRemoteAddress();
        InetSocketAddress sender = (InetSocketAddress) client.getLocalAddress();
        System.out.println("accepted=" + accepted.isBlocking() + "," + accepted.isConnected()
                + "," + (left.getPort() == server.getPort()) + "," + (right.getPort() == sender.getPort())
                + "," + (right == accepted.getRemoteAddress()));
        client.write(ByteBuffer.wrap(new byte[] {27}));
        ByteBuffer bytes = ByteBuffer.allocate(1);
        while (bytes.hasRemaining()) {
            if (accepted.read(bytes) < 0) {
                throw new AssertionError("Unexpected EOF");
            }
        }
        System.out.println("read=" + bytes.get(0) + "," + bytes.position());
        accepted.shutdownOutput();
        System.out.println("eof=" + client.read(ByteBuffer.allocate(1)));
    }

    public static void main(String[] args) throws Exception {
        InetAddress loopback = InetAddress.getByAddress(new byte[] {127, 0, 0, 1});
        ServerSocketChannel server = ServerSocketChannel.open();
        System.out.println("opened=" + server.isBlocking() + "," + server.isOpen() + ","
                + server.validOps() + "," + (server.getLocalAddress() == null));
        failure("unbound", () -> server.accept());
        failure("unresolved", () -> server.bind(InetSocketAddress.createUnresolved("unused", 0), 1));
        NetworkChannel network = server;
        System.out.println("bind=" + (network.bind(new InetSocketAddress(loopback, 0)) == server));
        InetSocketAddress local = (InetSocketAddress) server.getLocalAddress();
        System.out.println("local=" + (local.getPort() > 0) + "," + (local == network.getLocalAddress()));
        failure("already-bound", () -> server.bind(null));
        server.configureBlocking(false);
        System.out.println("empty-accept=" + (server.accept() == null));
        try (SocketChannel client = SocketChannel.open(local)) {
            SocketChannel accepted;
            while ((accepted = server.accept()) == null) {
                Thread.yield();
            }
            try {
                exchange(client, accepted, local);
            } finally {
                accepted.close();
            }
        }
        server.configureBlocking(true);
        try (SocketChannel client = SocketChannel.open(local); SocketChannel accepted = server.accept()) {
            exchange(client, accepted, local);
        }
        server.close();
        server.close();
        failure("closed-accept", () -> server.accept());
        failure("closed-address", () -> server.getLocalAddress());
        try (ServerSocketChannel interrupted = ServerSocketChannel.open()) {
            interrupted.bind(new InetSocketAddress(loopback, 0), -1);
            Thread.currentThread().interrupt();
            failure("interrupted", () -> interrupted.accept());
            System.out.println("interrupt-state=" + interrupted.isOpen() + "," + Thread.interrupted());
        }
    }
}
