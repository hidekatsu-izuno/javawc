import java.net.InetSocketAddress;
import java.nio.ByteBuffer;
import java.nio.channels.AsynchronousChannelGroup;
import java.nio.channels.AsynchronousServerSocketChannel;
import java.nio.channels.AsynchronousSocketChannel;
import java.nio.channels.CompletionHandler;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import java.util.concurrent.TimeUnit;

public final class AsynchronousChannelGroupProbe {
    private static final class Result<T> implements CompletionHandler<T, String> {
        final CountDownLatch ready = new CountDownLatch(1);
        String summary;

        @Override
        public void completed(T value, String attachment) {
            record(String.valueOf(value), attachment);
        }

        @Override
        public void failed(Throwable error, String attachment) {
            record(error.getClass().getName(), attachment);
        }

        private void record(String value, String attachment) {
            summary = value + "|" + attachment + "|"
                    + Thread.currentThread().getName().startsWith("channel-group-");
            ready.countDown();
        }

        String get() throws InterruptedException {
            if (!ready.await(3, TimeUnit.SECONDS)) {
                throw new AssertionError("Completion callback timed out");
            }
            return summary;
        }
    }

    private interface Checked {
        void run() throws Exception;
    }

    private static void fail(String label, Checked action) {
        try {
            action.run();
            throw new AssertionError("Expected failure in " + label);
        } catch (Exception error) {
            System.out.println(label + "|" + error.getClass().getName() + "|" + error.getMessage());
        }
    }

    private static void groupedSockets() throws Exception {
        ExecutorService pool = Executors.newSingleThreadExecutor(r -> new Thread(r, "channel-group-supplied"));
        AsynchronousChannelGroup group = AsynchronousChannelGroup.withThreadPool(pool);
        try (AsynchronousServerSocketChannel listener = AsynchronousServerSocketChannel.open(group);
             AsynchronousSocketChannel client = AsynchronousSocketChannel.open(group)) {
            listener.bind(new InetSocketAddress("127.0.0.1", 0));
            System.out.println("running|" + group.isShutdown() + "|" + group.isTerminated()
                    + "|" + group.awaitTermination(0, TimeUnit.NANOSECONDS));
            Future<AsynchronousSocketChannel> accepting = listener.accept();
            Result<Void> connected = new Result<>();
            client.connect(listener.getLocalAddress(), "connect-attachment", connected);
            System.out.println("connect|" + connected.get());
            try (AsynchronousSocketChannel accepted = accepting.get(3, TimeUnit.SECONDS)) {
                ByteBuffer read = ByteBuffer.allocate(1);
                Result<Integer> received = new Result<>();
                accepted.read(read, "read-attachment", received);
                int written = client.write(ByteBuffer.wrap(new byte[]{65})).get(3, TimeUnit.SECONDS);
                System.out.println("transfer|" + written + "|" + received.get() + "|" + read.get(0));

                group.shutdown();
                group.shutdown();
                System.out.println("orderly|" + group.isShutdown() + "|" + group.isTerminated()
                        + "|" + pool.isShutdown());
                fail("open-socket", () -> AsynchronousSocketChannel.open(group));
                fail("open-listener", () -> AsynchronousServerSocketChannel.open(group));
                try (AsynchronousSocketChannel outsider = AsynchronousSocketChannel.open(null)) {
                    Future<AsynchronousSocketChannel> rejected = listener.accept();
                    outsider.connect(listener.getLocalAddress()).get(3, TimeUnit.SECONDS);
                    try {
                        rejected.get(3, TimeUnit.SECONDS).close();
                        throw new AssertionError("Accepted a new group member after shutdown");
                    } catch (ExecutionException failure) {
                        Throwable cause = failure.getCause();
                        System.out.println("late-accept|" + cause.getClass().getName()
                                + "|" + cause.getCause().getClass().getName());
                    }
                }
                group.shutdownNow();
                System.out.println("forced-closed|" + listener.isOpen() + "|" + accepted.isOpen()
                        + "|" + client.isOpen());
            }
        } finally {
            group.shutdownNow();
        }
        System.out.println("terminated|" + group.awaitTermination(3, TimeUnit.SECONDS)
                + "|" + group.isTerminated() + "|" + pool.isShutdown() + "|" + pool.isTerminated());
    }

    public static void main(String[] args) throws Exception {
        groupedSockets();

        AsynchronousChannelGroup fixed = AsynchronousChannelGroup.withFixedThreadPool(
                1, r -> new Thread(r, "channel-group-fixed"));
        try (AsynchronousServerSocketChannel listener = AsynchronousServerSocketChannel.open(fixed)) {
            listener.bind(new InetSocketAddress("127.0.0.1", 0));
            Result<AsynchronousSocketChannel> pending = new Result<>();
            listener.accept("accept-attachment", pending);
            fixed.shutdownNow();
            System.out.println("pending-close|" + pending.get());
        } finally {
            fixed.shutdownNow();
        }
        System.out.println("fixed|" + fixed.awaitTermination(3, TimeUnit.SECONDS));

        ExecutorService cachedPool = Executors.newCachedThreadPool();
        AsynchronousChannelGroup cached = AsynchronousChannelGroup.withCachedThreadPool(cachedPool, -1);
        Thread.currentThread().interrupt();
        System.out.println("zero-interrupted|" + cached.awaitTermination(0, TimeUnit.NANOSECONDS)
                + "|" + Thread.currentThread().isInterrupted());
        fail("interrupted-await", () -> cached.awaitTermination(3, TimeUnit.SECONDS));
        System.out.println("interrupt-cleared|" + !Thread.currentThread().isInterrupted());
        cached.shutdown();
        System.out.println("cached|" + cached.awaitTermination(3, TimeUnit.SECONDS)
                + "|" + cachedPool.isTerminated());
        Thread.currentThread().interrupt();
        System.out.println("terminated-interrupted|" + cached.awaitTermination(1, TimeUnit.SECONDS)
                + "|" + Thread.interrupted());
        fail("pool-null", () -> AsynchronousChannelGroup.withThreadPool(null));
        fail("fixed-invalid", () -> AsynchronousChannelGroup.withFixedThreadPool(0, null));
        fail("fixed-null", () -> AsynchronousChannelGroup.withFixedThreadPool(1, null));
        fail("unit-null", () -> cached.awaitTermination(1, null));
    }
}
