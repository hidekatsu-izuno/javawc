import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.nio.ByteBuffer;
import java.nio.channels.AsynchronousServerSocketChannel;
import java.nio.channels.AsynchronousSocketChannel;
import java.nio.channels.SocketChannel;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.Future;
import java.util.concurrent.TimeUnit;

public class AsynchronousServerSocketChannelProbe {
    public static void main(String[] args) throws Exception {
        InetAddress loopback = InetAddress.getByAddress(new byte[] {127, 0, 0, 1});
        Object attachment = new Object();
        try (AsynchronousServerSocketChannel listener = AsynchronousServerSocketChannel.open()) {
            System.out.println("fresh=" + listener.isOpen() + "," + listener.getLocalAddress());
            AsynchronousSocketChannelProbe.failure("unbound", () -> listener.accept());
            System.out.println("bind=" + (listener.bind(new InetSocketAddress(loopback, 0), 8) == listener));
            InetSocketAddress address = (InetSocketAddress) listener.getLocalAddress();
            Future<AsynchronousSocketChannel> next = listener.accept();
            AsynchronousSocketChannelProbe.failure("pending", () -> listener.accept());
            try (SocketChannel client = SocketChannel.open(address);
                 AsynchronousSocketChannel connection = next.get(3, TimeUnit.SECONDS)) {
                System.out.println("accepted=" + connection.isOpen() + "," +
                    (address.getPort() == ((InetSocketAddress) connection.getLocalAddress()).getPort()) + "," +
                    (((InetSocketAddress) client.getLocalAddress()).getPort() ==
                      ((InetSocketAddress) connection.getRemoteAddress()).getPort()));
                client.write(ByteBuffer.wrap(new byte[] {9}));
                ByteBuffer input = ByteBuffer.allocate(1);
                System.out.println("payload=" + connection.read(input).get(3, TimeUnit.SECONDS) + "," + input.get(0));
            }
            AsynchronousSocketChannelProbe.Result<AsynchronousSocketChannel> callback =
                new AsynchronousSocketChannelProbe.Result<>();
            listener.accept(attachment, callback);
            try (SocketChannel client = SocketChannel.open(address);
                 AsynchronousSocketChannel accepted = callback.get(attachment)) {
                System.out.println("callback=" + accepted.isOpen());
            }
            AsynchronousSocketChannelProbe.Result<AsynchronousSocketChannel> interrupted =
                new AsynchronousSocketChannelProbe.Result<>();
            listener.accept(attachment, interrupted);
            Thread.sleep(30);
            listener.close();
            AsynchronousSocketChannelProbe.await(interrupted.complete);
            System.out.println("close-pending=" + (interrupted.attachment == attachment) + "," +
                interrupted.error.getClass().getSimpleName());
            try {
                listener.accept().get(3, TimeUnit.SECONDS);
            } catch (ExecutionException e) {
                System.out.println("closed=" + listener.isOpen() + "," + e.getCause().getClass().getSimpleName());
            }
        }
    }
}
