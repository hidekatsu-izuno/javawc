import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.nio.ByteBuffer;
import java.nio.channels.AsynchronousSocketChannel;
import java.nio.channels.ServerSocketChannel;
import java.nio.channels.SocketChannel;
import java.util.concurrent.TimeUnit;

public class AsynchronousSocketVectorProbe {
    public static void main(String[] args) throws Exception {
        Object attachment = new Object();
        InetAddress loopback = InetAddress.getByAddress(new byte[] {127, 0, 0, 1});
        try (ServerSocketChannel listener = ServerSocketChannel.open();
             AsynchronousSocketChannel client = AsynchronousSocketChannel.open()) {
            listener.bind(new InetSocketAddress(loopback, 0));
            client.connect(listener.getLocalAddress()).get(3, TimeUnit.SECONDS);
            try (SocketChannel peer = listener.accept()) {
                ByteBuffer first = ByteBuffer.allocate(2);
                first.position(1);
                ByteBuffer second = ByteBuffer.allocateDirect(2);
                ByteBuffer[] selected = {null, first, second, null};
                AsynchronousSocketChannelProbe.Result<Long> read = new AsynchronousSocketChannelProbe.Result<>();
                client.read(selected, 1, 2, 2, TimeUnit.SECONDS, attachment, read);
                selected[1] = null;
                peer.write(ByteBuffer.wrap(new byte[] {11, 12, 13}));
                System.out.println("vector-read=" + read.get(attachment) + "," + first.position()
                    + "," + second.position() + "," + first.get(1) + "," + second.get(1));
                first.flip();
                first.position(1);
                second.flip();
                AsynchronousSocketChannelProbe.Result<Long> write = new AsynchronousSocketChannelProbe.Result<>();
                client.write(new ByteBuffer[] {null, first, second}, 1, 2, 2, TimeUnit.SECONDS, attachment, write);
                ByteBuffer output = ByteBuffer.allocate(3);
                while (output.hasRemaining()) peer.read(output);
                System.out.println("vector-write=" + write.get(attachment) + "," + output.get(0)
                    + "," + output.get(1) + "," + output.get(2));
                AsynchronousSocketChannelProbe.failure("bounds", () ->
                    client.read(selected, 3, 2, 1, TimeUnit.SECONDS, attachment, read));
                AsynchronousSocketChannelProbe.failure("read-only", () ->
                    client.read(new ByteBuffer[]{first.asReadOnlyBuffer()}, 0, 1, 1, TimeUnit.SECONDS, attachment, read));
                AsynchronousSocketChannelProbe.failure("null-buffer", () ->
                    client.read(selected, 0, 1, 1, TimeUnit.SECONDS, attachment, read));
                AsynchronousSocketChannelProbe.Result<Long> timeout = new AsynchronousSocketChannelProbe.Result<>();
                ByteBuffer target = ByteBuffer.allocate(1);
                client.read(new ByteBuffer[] {target}, 0, 1, 15, TimeUnit.MILLISECONDS, attachment, timeout);
                AsynchronousSocketChannelProbe.await(timeout.complete);
                System.out.println("vector-timeout=" + timeout.error.getClass().getSimpleName() + ","
                    + (timeout.attachment == attachment) + "," + target.position());
            }
        }
    }
}
