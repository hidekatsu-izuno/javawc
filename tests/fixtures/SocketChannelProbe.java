import java.io.IOException;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.nio.ByteBuffer;
import java.nio.channels.NetworkChannel;
import java.nio.channels.SocketChannel;
import java.util.Arrays;

public class SocketChannelProbe {
    interface Operation {
        void run() throws Exception;
    }

    static void failure(String label, Operation operation) throws Exception {
        try {
            operation.run();
            throw new AssertionError(label);
        } catch (IOException | IllegalArgumentException | IllegalStateException expected) {
            System.out.println(label + "=" + expected.getClass().getSimpleName());
        }
    }

    static void receive(SocketChannel channel, ByteBuffer buffer) throws IOException {
        while (buffer.hasRemaining()) {
            if (channel.read(buffer) < 0) {
                throw new AssertionError("Unexpected EOF");
            }
        }
    }

    public static void main(String[] args) throws Exception {
        InetAddress loopback = InetAddress.getByAddress(new byte[] {127, 0, 0, 1});
        InetSocketAddress remote = new InetSocketAddress(loopback, Integer.parseInt(args[0]));
        SocketChannel channel = SocketChannel.open();
        System.out.println("created=" + channel.isBlocking() + "," + channel.isOpen() + ","
                + channel.validOps() + "," + channel.isConnected() + "," + channel.isConnectionPending()
                + "," + (channel.getLocalAddress() == null) + "," + (channel.getRemoteAddress() == null));
        failure("unconnected", () -> channel.read(ByteBuffer.allocate(1)));
        failure("no-pending", () -> channel.finishConnect());
        failure("unresolved", () -> channel.connect(InetSocketAddress.createUnresolved("unused", 42)));
        NetworkChannel network = channel;
        network.bind(new InetSocketAddress(loopback, 0));
        int localPort = ((InetSocketAddress) network.getLocalAddress()).getPort();
        failure("already-bound", () -> channel.bind(null));
        System.out.println("bound=" + (localPort > 0) + "," + (channel.configureBlocking(false) == channel));
        if (!channel.connect(remote)) {
            while (!channel.finishConnect()) {
                Thread.yield();
            }
        }
        System.out.println("connected=" + channel.isConnected() + "," + channel.isConnectionPending()
                + "," + !channel.isBlocking() + "," + channel.finishConnect());
        InetSocketAddress peer = (InetSocketAddress) channel.getRemoteAddress();
        InetSocketAddress local = (InetSocketAddress) channel.getLocalAddress();
        System.out.println("endpoints=" + Arrays.toString(peer.getAddress().getAddress()) + ","
                + (peer.getPort() == remote.getPort()) + ","
                + (localPort == local.getPort()) + "," + (peer == remote)
                + "," + (local == channel.getLocalAddress()));
        failure("already-connected", () -> channel.connect(remote));
        System.out.println("empty-read=" + channel.read(ByteBuffer.allocate(2)));
        channel.configureBlocking(true);
        failure("read-only", () -> channel.read(ByteBuffer.allocate(1).asReadOnlyBuffer()));
        ByteBuffer first = ByteBuffer.wrap(new byte[] {99, 11, 12}, 1, 2);
        ByteBuffer second = ByteBuffer.allocateDirect(2);
        second.put((byte) 13).put((byte) 14);
        second.flip();
        long write = 0;
        while (first.hasRemaining() || second.hasRemaining()) {
            write += channel.write(new ByteBuffer[] {first, second}, 0, 2);
        }
        System.out.println("written=" + write + "," + first.position() + "," + second.position());
        channel.shutdownOutput();
        failure("shutdown-output", () -> channel.write(ByteBuffer.wrap(new byte[] {1})));
        ByteBuffer response = ByteBuffer.allocate(8);
        response.position(2);
        response.limit(6);
        ByteBuffer left = response.slice();
        left.limit(2);
        ByteBuffer right = ByteBuffer.allocateDirect(2);
        long read = 0;
        while (left.hasRemaining() || right.hasRemaining()) {
            long step = channel.read(new ByteBuffer[] {left, right});
            if (step < 0) {
                throw new AssertionError("Unexpected scatter EOF");
            }
            read += step;
        }
        right.flip();
        System.out.println("received=" + read + "," + response.get(2) + "," + response.get(3)
                + "," + right.get() + "," + right.get());
        System.out.println("eof=" + channel.read(ByteBuffer.allocate(1)));
        channel.shutdownInput();
        System.out.println("shutdown-input=" + channel.read(ByteBuffer.allocate(1)));
        channel.close();
        channel.close();
        System.out.println("closed=" + channel.isOpen() + "," + channel.isConnected());
        failure("read-closed", () -> channel.read(ByteBuffer.allocate(1)));
        failure("configure-closed", () -> channel.configureBlocking(false));
        try (SocketChannel secondChannel = SocketChannel.open(remote)) {
            secondChannel.write(ByteBuffer.wrap(new byte[] {55}));
            secondChannel.shutdownOutput();
            ByteBuffer one = ByteBuffer.allocate(1);
            receive(secondChannel, one);
            System.out.println("open-connected=" + secondChannel.isBlocking() + "," + one.get(0));
        }
    }
}
