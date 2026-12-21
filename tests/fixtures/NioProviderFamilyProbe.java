import java.net.StandardProtocolFamily;
import java.nio.channels.ServerSocketChannel;
import java.nio.channels.SocketChannel;

// Protocol-family overloads for TCP channels were added in Java 15.
public class NioProviderFamilyProbe {
    public static void main(String[] args) throws Exception {
        NioProviderDiscoveryProbe.main(args);
        SocketChannel.open(StandardProtocolFamily.INET);
        ServerSocketChannel.open(StandardProtocolFamily.INET);
    }
}
