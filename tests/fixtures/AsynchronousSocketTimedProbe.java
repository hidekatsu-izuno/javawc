import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.nio.ByteBuffer;
import java.nio.channels.AsynchronousSocketChannel;
import java.nio.channels.ServerSocketChannel;
import java.nio.channels.SocketChannel;
import java.util.concurrent.TimeUnit;

public class AsynchronousSocketTimedProbe {
    public static void main(String[] args) throws Exception {
        Object attachment = new Object();
        InetAddress loopback = InetAddress.getByAddress(new byte[] {127, 0, 0, 1});
        try (ServerSocketChannel listener = ServerSocketChannel.open();
             AsynchronousSocketChannel client = AsynchronousSocketChannel.open()) {
            listener.bind(new InetSocketAddress(loopback, 0));
            client.connect(listener.getLocalAddress()).get(3, TimeUnit.SECONDS);
            try (SocketChannel peer = listener.accept()) {
                AsynchronousSocketChannelProbe.Result<Integer> read = new AsynchronousSocketChannelProbe.Result<>();
                ByteBuffer input = ByteBuffer.allocate(3);
                input.position(1);
                client.read(input, -1, TimeUnit.NANOSECONDS, attachment, read);
                peer.write(ByteBuffer.wrap(new byte[] {44}));
                System.out.println("negative-timeout=" + read.get(attachment) + "," + input.position() + "," + input.get(1));
                AsynchronousSocketChannelProbe.Result<Integer> unlimited = new AsynchronousSocketChannelProbe.Result<>();
                client.read(input, 0, null, attachment, unlimited);
                peer.write(ByteBuffer.wrap(new byte[] {45}));
                System.out.println("disabled-unit=" + unlimited.get(attachment) + "," + input.get(2));
                AsynchronousSocketChannelProbe.Result<Integer> write = new AsynchronousSocketChannelProbe.Result<>();
                client.write(ByteBuffer.wrap(new byte[] {55}), Long.MAX_VALUE, TimeUnit.DAYS, attachment, write);
                ByteBuffer output = ByteBuffer.allocate(1);
                peer.read(output);
                System.out.println("saturated-write=" + write.get(attachment) + "," + output.get(0));
                AsynchronousSocketChannelProbe.Result<Integer> timeout = new AsynchronousSocketChannelProbe.Result<>();
                input.clear();
                input.position(1);
                client.read(input, 15, TimeUnit.MILLISECONDS, attachment, timeout);
                AsynchronousSocketChannelProbe.await(timeout.complete);
                System.out.println("timeout=" + timeout.error.getClass().getSimpleName() + ","
                        + (timeout.attachment == attachment) + "," + input.position());
                AsynchronousSocketChannelProbe.failure("subsequent-read", () -> client.read(ByteBuffer.allocate(1)));
            }
        }
    }
}
