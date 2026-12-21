import java.nio.channels.*;
import java.nio.channels.spi.*;
import java.util.HashSet;
import java.util.Set;

public class NioChannelSpiProbe {
    static final class Channel extends AbstractSelectableChannel {
        int changes, closes;
        Channel(SelectorProvider provider) { super(provider); }
        public int validOps() { return SelectionKey.OP_READ; }
        protected void implConfigureBlocking(boolean block) { changes++; }
        protected void implCloseSelectableChannel() { closes++; }
    }

    static final class Key extends AbstractSelectionKey {
        final AbstractSelectableChannel channel;
        final Selector selector;
        int interest;
        Key(AbstractSelectableChannel channel, Selector selector, int interest, Object attachment) {
            this.channel = channel;
            this.selector = selector;
            this.interest = interest;
            attach(attachment);
        }
        public SelectableChannel channel() { return channel; }
        public Selector selector() { return selector; }
        public int readyOps() { return 0; }
        public int interestOps() { return interest; }
        public SelectionKey interestOps(int ops) { interest = ops; return this; }
    }

    static final class TestSelector extends AbstractSelector {
        final Set<SelectionKey> keys = new HashSet<>();
        int closes, wakeups;
        TestSelector(SelectorProvider provider) { super(provider); }
        protected SelectionKey register(AbstractSelectableChannel channel, int ops, Object attachment) {
            Key key = new Key(channel, this, ops, attachment);
            keys.add(key);
            return key;
        }
        public Set<SelectionKey> keys() { return keys; }
        public Set<SelectionKey> selectedKeys() { return keys; }
        int pending() { return cancelledKeys().size(); }
        public int selectNow() {
            for (SelectionKey key : cancelledKeys()) {
                deregister((AbstractSelectionKey)key);
                keys.remove(key);
            }
            cancelledKeys().clear();
            return 0;
        }
        public int select(long timeout) { return selectNow(); }
        public int select() {
            begin();
            try { return selectNow(); } finally { end(); }
        }
        public Selector wakeup() { wakeups++; return this; }
        protected void implCloseSelector() { closes++; selectNow(); }
    }

    public static void main(String[] args) throws Exception {
        SelectorProvider provider = SelectorProvider.provider();
        Channel channel = new Channel(provider);
        TestSelector selector = new TestSelector(provider);
        System.out.println((provider == selector.provider()) + ":" + (provider == channel.provider()));
        Object lock = channel.blockingLock();
        System.out.println((lock != null && lock != channel && lock == channel.blockingLock()) + ":" + channel.isBlocking());
        channel.configureBlocking(true).configureBlocking(false).configureBlocking(false);
        SelectionKey key = channel.register(selector, SelectionKey.OP_READ, "first");
        System.out.println(channel.changes + ":" + key.attachment() + ":" + channel.isRegistered());
        System.out.println((key == channel.register(selector, 0, "next")) + ":" + key.attachment() + ":" + key.interestOps());
        key.cancel();
        key.cancel();
        System.out.println(selector.pending() + ":" + key.isValid() + ":" + (key == channel.keyFor(selector)));
        selector.selectNow();
        System.out.println(selector.pending() + ":" + channel.isRegistered() + ":" + selector.keys().size());
        Thread.currentThread().interrupt();
        selector.select();
        System.out.println(selector.wakeups + ":" + Thread.interrupted());
        key = channel.register(selector, SelectionKey.OP_READ);
        channel.close();
        channel.close();
        System.out.println(channel.closes + ":" + selector.pending() + ":" + key.isValid());
        selector.close();
        selector.close();
        System.out.println(selector.closes + ":" + selector.isOpen() + ":" + channel.isRegistered());
    }
}
