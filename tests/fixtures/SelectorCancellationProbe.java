import java.nio.channels.*;

public class SelectorCancellationProbe {
    public static void main(String[] args) throws Exception {
        try (Selector selector = Selector.open(); SocketChannel channel = SocketChannel.open()) {
            channel.configureBlocking(false);
            SelectionKey key = channel.register(selector, SelectionKey.OP_READ);
            System.out.println(key.interestOpsOr(SelectionKey.OP_WRITE));
            System.out.println(key.interestOpsAnd(SelectionKey.OP_WRITE));
            System.out.println(key.interestOps());
            key.cancel();
            key.cancel();
            System.out.println(key.isValid() + "/" + selector.keys().size());
            try {
                key.interestOpsOr(SelectionKey.OP_READ);
                throw new AssertionError();
            } catch (CancelledKeyException expected) {
                System.out.println("cancelled");
            }
            System.out.println(selector.selectNow() + "/" + selector.keys().size()
                    + "/" + channel.isRegistered());
        }
    }
}
