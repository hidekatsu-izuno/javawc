import java.io.IOException;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.nio.ByteBuffer;
import java.nio.channels.SelectionKey;
import java.nio.channels.Selector;
import java.nio.channels.ServerSocketChannel;
import java.nio.channels.SocketChannel;
import java.util.Iterator;
import java.util.Set;

public class SelectorProbe {
    interface Operation {
        void run() throws Exception;
    }

    static void failure(String label, Operation operation) throws Exception {
        try {
            operation.run();
            throw new AssertionError(label);
        } catch (Exception expected) {
            System.out.println(label + "=" + expected.getClass().getSimpleName());
        }
    }

    public static void main(String[] args) throws Exception {
        InetAddress loopback = InetAddress.getByAddress(new byte[] {127, 0, 0, 1});
        try (Selector selector = Selector.open(); ServerSocketChannel listener = ServerSocketChannel.open()) {
            Set<SelectionKey> keys = selector.keys();
            Set<SelectionKey> selected = selector.selectedKeys();
            System.out.println("opened=" + selector.isOpen() + "," + keys.size() + "," + selected.size());
            failure("keys-clear", keys::clear);
            failure("blocking-register", () -> listener.register(selector, SelectionKey.OP_ACCEPT));
            listener.bind(new InetSocketAddress(loopback, 0));
            listener.configureBlocking(false);
            failure("invalid-interest", () -> listener.register(selector, SelectionKey.OP_READ));
            Object attachment = new Object();
            SelectionKey accepting = listener.register(selector, SelectionKey.OP_ACCEPT, attachment);
            failure("grow-selected", () -> selected.add(accepting));
            failure("blocking-registered", () -> listener.configureBlocking(true));
            System.out.println("registered=" + listener.isRegistered() + "," + (keys.size() == 1)
                    + "," + (listener.keyFor(selector) == accepting) + "," + (accepting.selector() == selector)
                    + "," + (accepting.channel() == listener) + "," + (accepting.attachment() == attachment));
            System.out.println("empty=" + selector.selectNow() + "," + selector.select(3));
            InetSocketAddress local = (InetSocketAddress) listener.getLocalAddress();
            try (SocketChannel client = SocketChannel.open(local)) {
                System.out.println("accept-ready=" + selector.select(2000) + "," + selected.size()
                        + "," + accepting.isAcceptable() + "," + accepting.readyOps());
                System.out.println("already-selected=" + selector.selectNow());
                Iterator<SelectionKey> iterator = selected.iterator();
                System.out.println("iterator=" + (iterator.next() == accepting));
                iterator.remove();
                try (SocketChannel accepted = listener.accept()) {
                    accepted.configureBlocking(false);
                    SelectionKey reading = accepted.register(selector, SelectionKey.OP_READ);
                    System.out.println("refresh="
                            + (accepted.register(selector, SelectionKey.OP_READ, attachment) == reading)
                            + "," + (reading.attachment() == attachment) + "," + (reading.attach("new") == attachment)
                            + "," + reading.attachment());
                    client.write(ByteBuffer.wrap(new byte[] {71}));
                    System.out.println("read-ready=" + selector.select(2000) + "," + reading.isReadable()
                            + "," + reading.isWritable() + "," + selected.contains(reading));
                    ByteBuffer one = ByteBuffer.allocate(1);
                    for (;;) {
                        int count = accepted.read(one);
                        if (count < 0) throw new IOException("Unexpected EOF");
                        if (count == 1) break;
                    }
                    System.out.println("read=" + one.get(0));
                    reading.cancel();
                    failure("cancelled-ready", reading::readyOps);
                    System.out.println("cancelled=" + reading.isValid() + "," + selector.selectNow()
                            + "," + (accepted.keyFor(selector) == null) + "," + selected.isEmpty());
                }
            }
            System.out.println("wakeup=" + (selector.wakeup() == selector) + "," + selector.select());
            Thread worker = new Thread(() -> {
                try { Thread.sleep(10); }
                catch (InterruptedException expected) { throw new AssertionError(expected); }
                selector.wakeup();
            });
            worker.start();
            System.out.println("async-wakeup=" + selector.select());
            worker.join();
            Thread.currentThread().interrupt();
            System.out.println("interrupt=" + selector.select() + "," + Thread.interrupted());
            failure("negative-timeout", () -> selector.select(-1));
            selector.close();
            System.out.println("closed=" + selector.isOpen() + "," + accepting.isValid()
                    + "," + (listener.keyFor(selector) == null) + "," + keys.size() + "," + selected.size());
            failure("closed-select", selector::selectNow);
            failure("closed-keys", selector::keys);
            failure("closed-register", () -> listener.register(selector, SelectionKey.OP_ACCEPT));
        }
    }
}
