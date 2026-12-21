import java.net.ProtocolFamily;
import java.net.StandardProtocolFamily;
import java.nio.channels.*;
import java.nio.channels.spi.*;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.ThreadFactory;

public class NioProviderDiscoveryProbe {
    public static class Installed extends SelectorProvider {
        public Installed() { System.out.println("selector constructed"); }
        public DatagramChannel openDatagramChannel() { System.out.println("udp"); return null; }
        public DatagramChannel openDatagramChannel(ProtocolFamily family) { System.out.println("udp family"); return null; }
        public Channel inheritedChannel() { System.out.println("inherited"); return null; }
        public Pipe openPipe() { System.out.println("pipe"); return null; }
        public AbstractSelector openSelector() { System.out.println("selector"); return null; }
        public ServerSocketChannel openServerSocketChannel() { System.out.println("listen"); return null; }
        public SocketChannel openSocketChannel() { System.out.println("connect"); return null; }
        public ServerSocketChannel openServerSocketChannel(ProtocolFamily f) { System.out.println("listen family"); return null; }
        public SocketChannel openSocketChannel(ProtocolFamily f) { System.out.println("connect family"); return null; }
    }
    public static class OverrideProvider extends Installed {
        public OverrideProvider() { System.out.println("property selected"); }
    }
    public static class Async extends AsynchronousChannelProvider {
        public Async() { System.out.println("async constructed"); }
        public AsynchronousChannelGroup openAsynchronousChannelGroup(int n, ThreadFactory f) { return null; }
        public AsynchronousChannelGroup openAsynchronousChannelGroup(ExecutorService e, int n) { return null; }
        public AsynchronousSocketChannel openAsynchronousSocketChannel(AsynchronousChannelGroup g) {
            System.out.println("async connect"); return null;
        }
        public AsynchronousServerSocketChannel openAsynchronousServerSocketChannel(AsynchronousChannelGroup g) {
            System.out.println("async listen"); return null;
        }
    }
    public static void main(String[] args) throws Exception {
        String key = "java.nio.channels.spi.SelectorProvider";
        System.setProperty(key, OverrideProvider.class.getName());
        SocketChannel.open();
        System.clearProperty(key);
        System.out.println(SelectorProvider.provider() instanceof OverrideProvider);
        ServerSocketChannel.open();
        DatagramChannel.open();
        DatagramChannel.open(StandardProtocolFamily.INET);
        Pipe.open();
        Selector.open();
        System.inheritedChannel();
        AsynchronousSocketChannel.open();
        System.setProperty("java.nio.channels.spi.AsynchronousChannelProvider", "invalid.Provider");
        AsynchronousServerSocketChannel.open();
        System.out.println(AsynchronousChannelProvider.provider() instanceof Async);
    }
}
