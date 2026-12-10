import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.SocketOption;
import java.net.StandardSocketOptions;
import java.nio.ByteBuffer;
import java.nio.channels.AsynchronousServerSocketChannel;
import java.nio.channels.AsynchronousSocketChannel;
import java.nio.channels.NetworkChannel;
import java.util.concurrent.Future;
import java.util.concurrent.TimeUnit;

public class AsyncSocketOptionsProbe {
    @SuppressWarnings({"rawtypes", "unchecked"})
    public static void main(String[] args) throws Exception {
        SocketOption<Integer> receive = StandardSocketOptions.SO_RCVBUF;
        SocketOption<Boolean> noDelay = StandardSocketOptions.TCP_NODELAY;
        System.out.println("typed=" + receive.name() + "," + receive.type().getSimpleName() +
                "," + noDelay + "," + (noDelay.type() == Boolean.class));
        try (AsynchronousServerSocketChannel listener = AsynchronousServerSocketChannel.open();
             AsynchronousSocketChannel client = AsynchronousSocketChannel.open()) {
            System.out.println("supported=" + listener.supportedOptions().contains(receive) +
                    "," + listener.supportedOptions().contains(noDelay) +
                    "," + client.supportedOptions().contains(noDelay) +
                    "," + client.supportedOptions().contains(StandardSocketOptions.SO_LINGER));
            boolean reuse = listener.getOption(StandardSocketOptions.SO_REUSEADDR);
            NetworkChannel network = listener;
            boolean returned = network.setOption(StandardSocketOptions.SO_REUSEADDR, false) == listener;
            System.out.println("reuse=" + reuse + "," + returned + "," +
                    network.getOption(StandardSocketOptions.SO_REUSEADDR));
            listener.setOption(receive, 32768);
            client.setOption(StandardSocketOptions.SO_SNDBUF, 16384);
            client.setOption(StandardSocketOptions.SO_KEEPALIVE, true).setOption(noDelay, true);
            System.out.println("socket-options=" + listener.getOption(receive) + "," +
                    client.getOption(StandardSocketOptions.SO_SNDBUF) + "," +
                    client.getOption(StandardSocketOptions.SO_KEEPALIVE) + "," + client.getOption(noDelay));
            AsynchronousSocketChannelProbe.failure("unsupported", () ->
                listener.setOption(noDelay, true));
            AsynchronousSocketChannelProbe.failure("range", () -> client.setOption(receive, -1));
            AsynchronousSocketChannelProbe.failure("type", () ->
                client.setOption((SocketOption) receive, "incorrect"));
            AsynchronousSocketChannelProbe.failure("immutable", () ->
                client.supportedOptions().remove(noDelay));
            try {
                SocketOption<Boolean> reusePort = (SocketOption<Boolean>) StandardSocketOptions.class.getField("SO_REUSEPORT").get(null);
                client.setOption(reusePort, true);
                System.out.println("reuse-port=" + client.getOption(reusePort));
            } catch (NoSuchFieldException release8) {
                System.out.println("reuse-port=absent");
            }
            InetAddress loopback = InetAddress.getByAddress(new byte[] {127, 0, 0, 1});
            listener.bind(new InetSocketAddress(loopback, 0));
            Future<AsynchronousSocketChannel> pending = listener.accept();
            client.connect(listener.getLocalAddress()).get(3, TimeUnit.SECONDS);
            try (AsynchronousSocketChannel peer = pending.get(3, TimeUnit.SECONDS)) {
                client.write(ByteBuffer.wrap(new byte[] {17})).get(3, TimeUnit.SECONDS);
                ByteBuffer read = ByteBuffer.allocate(1);
                int received = peer.read(read).get(3, TimeUnit.SECONDS);
                System.out.println("payload=" + received + "," + read.get(0) + "," + client.getOption(noDelay));
            }
            client.close();
            AsynchronousSocketChannelProbe.failure("closed", () -> client.getOption(noDelay));
        }
    }
}
