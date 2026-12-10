import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.nio.ByteBuffer;
import java.nio.channels.AsynchronousByteChannel;
import java.nio.channels.AsynchronousSocketChannel;
import java.nio.channels.CompletionHandler;
import java.nio.channels.ServerSocketChannel;
import java.nio.channels.SocketChannel;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.Future;
import java.util.concurrent.TimeUnit;

public class AsynchronousSocketChannelProbe {
    interface Operation {
        void run() throws Exception;
    }

    static void failure(String label, Operation operation) throws Exception {
        try {
            operation.run();
            throw new AssertionError(label);
        } catch (ExecutionException expected) {
            System.out.println(label + "=" + expected.getCause().getClass().getSimpleName());
        } catch (Exception expected) {
            System.out.println(label + "=" + expected.getClass().getSimpleName());
        }
    }

    static void await(CountDownLatch completed) throws Exception {
        if (!completed.await(3, TimeUnit.SECONDS)) {
            throw new AssertionError("completion did not run");
        }
    }

    static final class Result<V> implements CompletionHandler<V, Object> {
        final CountDownLatch complete = new CountDownLatch(1);
        V value;
        Object attachment;
        Throwable error;

        public void completed(V value, Object attachment) {
            this.value = value;
            this.attachment = attachment;
            complete.countDown();
        }

        public void failed(Throwable error, Object attachment) {
            this.error = error;
            this.attachment = attachment;
            complete.countDown();
        }

        V get(Object expected) throws Exception {
            await(complete);
            if (error != null || attachment != expected) {
                throw new AssertionError(error);
            }
            return value;
        }
    }

    public static void main(String[] args) throws Exception {
        Object attachment = new Object();
        InetAddress loopback = InetAddress.getByAddress(new byte[] {127, 0, 0, 1});
        try (ServerSocketChannel listener = ServerSocketChannel.open();
             AsynchronousSocketChannel client = AsynchronousSocketChannel.open()) {
            listener.bind(new InetSocketAddress(loopback, 0));
            InetSocketAddress server = (InetSocketAddress) listener.getLocalAddress();
            System.out.println("fresh=" + client.isOpen() + "," + (client.getLocalAddress() == null)
                    + "," + (client.getRemoteAddress() == null));
            failure("unconnected", () -> client.read(ByteBuffer.allocate(1)));
            client.bind(new InetSocketAddress(loopback, 0));
            System.out.println("connected=" + (client.connect(server).get(3, TimeUnit.SECONDS) == null)
                    + "," + (((InetSocketAddress) client.getRemoteAddress()).getPort() == server.getPort()));
            try (SocketChannel peer = listener.accept()) {
                AsynchronousByteChannel byteChannel = client;
                ByteBuffer target = ByteBuffer.allocate(4);
                target.position(2);
                Future<Integer> first = byteChannel.read(target);
                failure("read-pending", () -> byteChannel.read(ByteBuffer.allocate(1)));
                peer.write(ByteBuffer.wrap(new byte[] {91}));
                System.out.println("future-read=" + first.get(3, TimeUnit.SECONDS)
                        + "," + target.position() + "," + target.get(2));
                failure("read-only", () -> byteChannel.read(ByteBuffer.allocate(1).asReadOnlyBuffer()));
                ByteBuffer data = ByteBuffer.wrap(new byte[] {5, 6}, 1, 1);
                int written = byteChannel.write(data).get(3, TimeUnit.SECONDS);
                ByteBuffer fromFuture = ByteBuffer.allocate(1);
                peer.read(fromFuture);
                System.out.println("future-write=" + written + "," + data.position() + "," + fromFuture.get(0));

                Result<Integer> read = new Result<>();
                ByteBuffer single = ByteBuffer.allocate(1);
                byteChannel.read(single, attachment, read);
                peer.write(ByteBuffer.wrap(new byte[] {77}));
                System.out.println("handler-read=" + read.get(attachment) + "," + single.get(0));
                Result<Integer> write = new Result<>();
                byteChannel.write(ByteBuffer.wrap(new byte[] {88}), attachment, write);
                ByteBuffer fromHandler = ByteBuffer.allocate(1);
                peer.read(fromHandler);
                System.out.println("handler-write=" + write.get(attachment) + "," + fromHandler.get(0));
                client.shutdownOutput();
                System.out.println("half-close=" + peer.read(ByteBuffer.allocate(1)));
                Result<Integer> aborted = new Result<>();
                byteChannel.read(ByteBuffer.allocate(1), attachment, aborted);
                Thread.sleep(30);
                byteChannel.close();
                await(aborted.complete);
                System.out.println("handler-close=" + aborted.error.getClass().getSimpleName()
                        + "," + (aborted.attachment == attachment) + "," + byteChannel.isOpen());
                failure("closed", () -> byteChannel.read(ByteBuffer.allocate(1)).get(3, TimeUnit.SECONDS));
            }

            try (AsynchronousSocketChannel other = AsynchronousSocketChannel.open()) {
                Result<Void> connect = new Result<>();
                other.connect(server, attachment, connect);
                System.out.println("handler-connect=" + (connect.get(attachment) == null));
                try (SocketChannel peer = listener.accept()) {
                    System.out.println("accepted=" + peer.isConnected());
                }
            }
        }
    }
}
