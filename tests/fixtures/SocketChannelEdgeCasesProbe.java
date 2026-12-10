import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.SocketAddress;
import java.nio.ByteBuffer;
import java.nio.channels.SocketChannel;

public class SocketChannelEdgeCasesProbe {
    interface Operation {
        void run() throws Exception;
    }

    static void failure(String name, Operation operation) throws Exception {
        try {
            operation.run();
            throw new AssertionError(name);
        } catch (Exception expected) {
            System.out.println(name + ":" + expected.getClass().getSimpleName());
        }
    }

    public static void main(String[] args) throws Exception {
        InetAddress loopback = InetAddress.getByAddress(new byte[] {127, 0, 0, 1});
        InetSocketAddress remote = new InetSocketAddress(loopback, Integer.parseInt(args[0]));
        try (SocketChannel socket = SocketChannel.open()) {
            failure("configure-after-close", () -> {
                SocketChannel closed = SocketChannel.open();
                closed.close();
                closed.configureBlocking(true);
            });
            failure("null", () -> socket.connect(null));
            failure("wrong-address", () -> socket.connect(new SocketAddress() {}));
            System.out.println("wildcard-bound=" + (socket.bind(null).getLocalAddress() != null));
            socket.connect(remote);
            failure("invalid-range", () -> socket.read(new ByteBuffer[0], -1, 1));
            failure("null-buffer", () -> socket.read((ByteBuffer) null));
            failure("null-buffer-element", () -> socket.write(new ByteBuffer[1]));
            socket.shutdownInput();
            System.out.println("empty-on-read-shut=" + socket.read(ByteBuffer.allocate(0)));
            System.out.println("empty-vector-read-shut=" + socket.read(new ByteBuffer[] {ByteBuffer.allocate(0)}));
            socket.write(ByteBuffer.wrap(new byte[] {11, 12, 13, 14}));
            socket.shutdownOutput();
            failure("empty-on-write-shut", () -> socket.write(ByteBuffer.allocate(0)));
            failure("empty-vector-write-shut", () -> socket.write(new ByteBuffer[0]));
        }
        try (SocketChannel socket = SocketChannel.open(remote)) {
            socket.write(ByteBuffer.wrap(new byte[] {55}));
            socket.shutdownOutput();
            Thread.currentThread().interrupt();
            failure("interrupt", () -> socket.read(ByteBuffer.allocate(1)));
            System.out.println("interrupt-state=" + socket.isOpen() + "," + Thread.interrupted());
        }
    }
}
