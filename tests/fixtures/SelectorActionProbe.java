import java.io.IOException;
import java.nio.channels.*;
import java.util.function.Consumer;

public class SelectorActionProbe {
    public static void main(String[] args) throws Exception {
        Pipe pipe = Pipe.open();
        try (Selector selector = Selector.open();
             Pipe.SourceChannel source = pipe.source();
             Pipe.SinkChannel sink = pipe.sink()) {
            sink.configureBlocking(false);
            SelectionKey key = sink.register(selector, SelectionKey.OP_WRITE, "sink");
            Consumer<SelectionKey> action = selected -> System.out.println(
                    selected.attachment() + ":" + selected.isWritable() + ":"
                    + selector.selectedKeys().size());
            System.out.println(selector.selectNow(action));
            System.out.println(selector.select(action, 1000));
            System.out.println(selector.selectNow());
            System.out.println(selector.select(action));
            System.out.println(selector.selectedKeys().contains(key));
            selector.selectedKeys().clear();
            try {
                selector.selectNow(k -> { throw new IllegalArgumentException("callback"); });
                throw new AssertionError();
            } catch (IllegalArgumentException expected) {
                System.out.println(expected.getMessage());
            }
            System.out.println(selector.selectNow(k -> {
                try {
                    selector.selectNow();
                    throw new AssertionError();
                } catch (IllegalStateException expected) {
                    System.out.println("reentrant");
                } catch (IOException unexpected) {
                    throw new AssertionError(unexpected);
                }
            }));
            try {
                selector.select(action, -1);
                throw new AssertionError();
            } catch (IllegalArgumentException expected) {
                System.out.println("negative");
            }
            try {
                selector.selectNow(null);
                throw new AssertionError();
            } catch (NullPointerException expected) {
                System.out.println("null");
            }
            key.cancel();
            System.out.println(selector.selectNow(action));
            selector.wakeup();
            System.out.println(selector.select(action));
        }
    }
}
