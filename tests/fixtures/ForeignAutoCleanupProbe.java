import java.lang.foreign.Arena;
import java.lang.foreign.MemorySegment;
import java.lang.ref.Reference;
import java.nio.ByteBuffer;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;

import static java.lang.foreign.ValueLayout.JAVA_INT;

public class ForeignAutoCleanupProbe {
    private static final LinkedBlockingQueue<String> events = new LinkedBlockingQueue<>();
    private static volatile ByteBuffer retained;

    private static void record(String name, MemorySegment view) {
        events.add(name + " " + view.byteSize() + " " + view.get(JAVA_INT, 0)
                + " " + (view.scope() == Arena.global().scope()) + " " + view.isReadOnly());
    }

    private static void install(MemorySegment source) {
        Arena auto = Arena.ofAuto();
        source.asReadOnly().reinterpret(auto, view -> record("first", view));
        source.reinterpret(4, auto, view -> {
            record("second", view);
            throw new IllegalStateException("keep draining");
        });
        MemorySegment own = auto.allocateFrom(JAVA_INT, 73);
        own.reinterpret(auto, view -> record("self", view));
        retained = own.asSlice(0).asByteBuffer();
    }

    public static void main(String[] args) throws Exception {
        MemorySegment source = Arena.global().allocate(8, 4);
        source.reinterpret(Arena.global(), view -> events.add("global"));
        install(source);
        source.set(JAVA_INT, 0, 42);
        System.gc();
        System.out.println(events.isEmpty());
        Reference.reachabilityFence(retained);
        retained = null;
        for (int i = 0; i < 3; i++) {
            String event = null;
            for (int retry = 0; retry < 20 && event == null; retry++) {
                System.gc();
                event = events.poll(100, TimeUnit.MILLISECONDS);
            }
            if (event == null) throw new AssertionError("callback " + i + " missing");
            System.out.println(event);
        }
        System.gc();
        System.out.println(events.isEmpty());
    }
}
