import java.nio.channels.*;
import java.nio.channels.spi.AsynchronousChannelProvider;
import java.util.concurrent.*;

public final class AsyncProviderProbe {
    private static class Provider extends AsynchronousChannelProvider {
        int opens;

        public AsynchronousChannelGroup openAsynchronousChannelGroup(int n, ThreadFactory factory) {
            return new Group(this);
        }
        public AsynchronousChannelGroup openAsynchronousChannelGroup(ExecutorService pool, int size) {
            return new Group(this);
        }
        public AsynchronousSocketChannel openAsynchronousSocketChannel(AsynchronousChannelGroup group) {
            if (group.provider() != this) throw new AssertionError();
            opens++;
            return null;
        }
        public AsynchronousServerSocketChannel openAsynchronousServerSocketChannel(AsynchronousChannelGroup group) {
            if (group.provider() != this) throw new AssertionError();
            opens += 2;
            return null;
        }
    }

    private static class Group extends AsynchronousChannelGroup {
        Group(AsynchronousChannelProvider provider) { super(provider); }
        public boolean isShutdown() { return false; }
        public boolean isTerminated() { return false; }
        public void shutdown() {}
        public void shutdownNow() {}
        public boolean awaitTermination(long timeout, TimeUnit unit) { return false; }
    }

    public static void main(String[] args) throws Exception {
        AsynchronousChannelProvider provider = AsynchronousChannelProvider.provider();
        System.out.println(provider == AsynchronousChannelProvider.provider());
        Provider custom = new Provider();
        Group foreign = new Group(custom);
        AsynchronousSocketChannel.open(foreign);
        AsynchronousServerSocketChannel.open(foreign);
        System.out.println("custom=" + custom.opens);
        try {
            provider.openAsynchronousSocketChannel(foreign);
            throw new AssertionError();
        } catch (IllegalChannelGroupException expected) {
            System.out.println("foreign rejected");
        }
        AsynchronousChannelGroup group = provider.openAsynchronousChannelGroup(
                1, Executors.defaultThreadFactory());
        try (AsynchronousSocketChannel client = AsynchronousSocketChannel.open(group);
             AsynchronousServerSocketChannel server = provider.openAsynchronousServerSocketChannel(group)) {
            System.out.println("group=" + (group.provider() == provider));
            System.out.println("client=" + (client.provider() == provider));
            System.out.println("server=" + (server.provider() == provider));
            group.shutdown();
            System.out.println("open=" + client.isOpen() + ":" + server.isOpen());
        } finally {
            group.shutdownNow();
            System.out.println("terminated=" + group.awaitTermination(5, TimeUnit.SECONDS));
        }
    }
}
