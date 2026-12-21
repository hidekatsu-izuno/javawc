import java.nio.ByteBuffer;
import java.nio.channels.*;
import java.nio.channels.spi.SelectorProvider;

public class NioPipeProbe {
    public static void main(String[] args) throws Exception {
        SelectorProvider provider = SelectorProvider.provider();
        Pipe pipe = provider.openPipe();
        try (Pipe.SourceChannel source = pipe.source();
             Pipe.SinkChannel sink = pipe.sink();
             Selector selector = provider.openSelector()) {
            System.out.println(source.provider() == provider && sink.provider() == provider
                    && selector.provider() == provider && source.blockingLock() == source.blockingLock());
            source.configureBlocking(false);
            SelectionKey key = source.register(selector, SelectionKey.OP_READ);
            ByteBuffer target = ByteBuffer.allocate(8);
            System.out.println(source.read(target) + ":" + selector.selectNow());
            ByteBuffer first = ByteBuffer.wrap(new byte[]{1,2});
            ByteBuffer last = ByteBuffer.wrap(new byte[]{3,4});
            System.out.println(sink.write(new ByteBuffer[]{first, last}));
            System.out.println(selector.selectNow() + ":" + key.isReadable());
            System.out.println(source.read(target));
            target.flip();
            System.out.println(target.getInt());
            sink.close();
            target.clear();
            System.out.println(source.read(target));
        }
    }
}
