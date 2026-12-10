import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.SocketException;
import java.nio.ByteBuffer;
import java.nio.channels.ServerSocketChannel;
import java.nio.channels.SocketChannel;

public class ChannelSocketOptionsProbe {
    public static void main(String[] args) throws Exception {
        InetAddress loopback = InetAddress.getByAddress(new byte[] {127, 0, 0, 1});
        try (ServerSocketChannel listener = ServerSocketChannel.open();
             SocketChannel client = SocketChannel.open()) {
            listener.socket().setReceiveBufferSize(32768);
            client.socket().setReceiveBufferSize(16384);
            client.socket().setSendBufferSize(24576);
            client.socket().setKeepAlive(true);
            System.out.println("before=" + listener.socket().getReceiveBufferSize() + "," +
                    client.socket().getReceiveBufferSize() + "," + client.socket().getSendBufferSize() +
                    "," + client.socket().getKeepAlive());
            listener.bind(new InetSocketAddress(loopback, 0));
            client.connect(listener.getLocalAddress());
            try (SocketChannel peer = listener.accept()) {
                System.out.println("after=" + listener.socket().getReceiveBufferSize() + "," +
                        client.socket().getReceiveBufferSize() + "," + client.socket().getSendBufferSize() +
                        "," + client.socket().getKeepAlive());
                client.socket().setSendBufferSize(32768);
                client.socket().setKeepAlive(false);
                peer.write(ByteBuffer.wrap(new byte[] {27}));
                System.out.println("live=" + client.socket().getSendBufferSize() + "," +
                        client.socket().getKeepAlive() + "," + client.socket().getInputStream().read());
            }
            client.close();
            try {
                client.socket().getReceiveBufferSize();
            } catch (SocketException expected) {
                System.out.println("closed=" + expected.getClass().getSimpleName());
            }
        }
    }
}
