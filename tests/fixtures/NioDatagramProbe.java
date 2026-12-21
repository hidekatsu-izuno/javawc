import java.net.*;
import java.nio.ByteBuffer;
import java.nio.channels.*;
import java.nio.channels.spi.SelectorProvider;

public class NioDatagramProbe {
    public static void main(String[] args) throws Exception {
        SelectorProvider provider = SelectorProvider.provider();
        InetAddress loop = InetAddress.getByName("127.0.0.1");
        try (DatagramChannel receiver = provider.openDatagramChannel(StandardProtocolFamily.INET);
             DatagramChannel sender = DatagramChannel.open(StandardProtocolFamily.INET);
             Selector selector = provider.openSelector()) {
            System.out.println(receiver.provider() == provider && sender.provider() == provider);
            System.out.println(receiver.socket().getChannel() == receiver);
            receiver.bind(new InetSocketAddress(loop, 0));
            sender.bind(new InetSocketAddress(loop, 0));
            sender.connect(receiver.getLocalAddress());
            System.out.println(sender.isConnected() + ":" + sender.validOps());
            receiver.configureBlocking(false);
            SelectionKey key = receiver.register(selector, SelectionKey.OP_READ);
            System.out.println(selector.selectNow() == 0);
            ByteBuffer payload = ByteBuffer.wrap(new byte[]{9,8,7});
            System.out.println(sender.write(payload) + ":" + payload.position());
            System.out.println(selector.select(2000) == 1 && key.isReadable());
            selector.selectedKeys().clear();
            System.out.println(selector.selectNow() == 1 && key.isReadable());
            selector.selectedKeys().clear();
            ByteBuffer buffer = ByteBuffer.allocate(2);
            SocketAddress remote = receiver.receive(buffer);
            System.out.println(remote.equals(sender.getLocalAddress()) + ":" + buffer.position());
            System.out.println(buffer.get(0) + ":" + buffer.get(1));
            System.out.println(selector.selectNow() == 0);
            key.interestOps(SelectionKey.OP_WRITE);
            System.out.println(selector.select(2000) == 1 && key.isWritable());
            sender.disconnect();
            System.out.println(sender.isConnected());
        }
    }
}
