import java.lang.foreign.Arena;
import java.lang.foreign.MemorySegment;
import java.util.Arrays;
import static java.lang.foreign.ValueLayout.*;

public class ForeignArenaProbe {
    private static void check(Runnable task) {
        try {
            task.run();
            System.out.println("ok");
        } catch (RuntimeException ex) {
            System.out.println(ex.getClass().getName());
        }
    }

    private static void exercise(Arena arena) throws InterruptedException {
        MemorySegment s = arena.allocate(32, 32);
        MemorySegment other = arena.allocate(JAVA_LONG, 2);
        MemorySegment part = s.asSlice(8, 16, 8);
        System.out.println(s.isNative() + " " + s.isMapped() + " " + s.heapBase().isEmpty());
        System.out.println((s.address() != 0) + " " + (s.address() % 32) + " "
                + (part.address() - s.address()) + " " + (s.maxByteAlignment() >= 32));
        System.out.println((arena.scope() == s.scope()) + " " + (s.scope() == other.scope())
                + " " + (s.scope() == part.scope()) + " " + arena.scope().isAlive());
        System.out.println(Arrays.toString(s.toArray(JAVA_LONG)));
        part.setAtIndex(JAVA_LONG, 1, 1234L);
        System.out.println(s.get(JAVA_LONG, 16));
        other.copyFrom(part);
        System.out.println(other.mismatch(part) + " " + s.asOverlappingSlice(other).isPresent());
        System.out.println(s.asOverlappingSlice(part).get().byteSize());
        System.out.println(arena.allocate(0).byteSize() + " " + arena.allocate(JAVA_DOUBLE).byteSize());
        check(() -> arena.allocate(-1));
        check(() -> arena.allocate(1, 3));
        check(() -> arena.allocate(JAVA_INT, -2));
        check(() -> part.get(JAVA_INT, 1));
        check(() -> s.asSlice(1, 8, 8));
        check(() -> s.asSlice(0, 8, 0));
        Thread worker = new Thread(() -> {
            System.out.println(s.isAccessibleBy(Thread.currentThread()));
            check(() -> s.get(JAVA_LONG, 16));
            check(() -> other.set(JAVA_INT, 0, 101));
            check(() -> arena.allocate(1));
        });
        worker.start();
        worker.join();
        System.out.println(other.get(JAVA_INT, 0));
        arena.close();
        System.out.println(s.scope().isAlive() + " " + s.isAccessibleBy(Thread.currentThread()));
        System.out.println(s.byteSize() + " " + part.asSlice(2).byteSize() + " " + part.asByteBuffer().capacity());
        check(() -> s.get(JAVA_LONG, 0));
        check(() -> s.set(JAVA_LONG, 0, 2L));
        check(() -> part.fill((byte) 0));
        check(() -> other.copyFrom(part));
        check(() -> other.mismatch(part));
        check(() -> MemorySegment.mismatch(s, 0, 4, part, 0, 4));
        check(() -> s.toArray(JAVA_SHORT));
        check(() -> arena.allocate(16));
        check(() -> arena.close());
    }

    private static void typedViews() {
        Arena arena = Arena.ofConfined();
        MemorySegment source = arena.allocate(32, 8);
        var bytes = source.asByteBuffer().order(java.nio.ByteOrder.nativeOrder());
        var ints = bytes.asIntBuffer();
        var window = ints.position(1).slice().asReadOnlyBuffer();
        var chars = bytes.asCharBuffer();
        var doubles = bytes.asDoubleBuffer();
        ints.put(1, 129);
        System.out.println(source.getAtIndex(JAVA_INT, 1) + " " + window.get(0));
        doubles.put(1, 1.5);
        System.out.println(source.getAtIndex(JAVA_DOUBLE, 1));
        chars.put(0, 'A');
        System.out.println(source.getAtIndex(JAVA_CHAR, 0));
        check(() -> source.asSlice(8, JAVA_DOUBLE));
        check(() -> source.asSlice(3, JAVA_INT));
        check(() -> source.asSlice(32, JAVA_BYTE));
        arena.close();
        check(() -> window.get(0));
        check(() -> chars.put(0, 'a'));
        check(() -> doubles.get(1));
        check(() -> ints.get(new int[2]));
        check(() -> ints.put(1, 100));
    }

    public static void main(String[] args) throws InterruptedException {
        typedViews();
        exercise(Arena.ofConfined());
        exercise(Arena.ofShared());
        Arena auto = Arena.ofAuto();
        Arena global = Arena.global();
        System.out.println((global == Arena.global()) + " " + auto.scope().equals(global.scope()));
        check(() -> auto.close());
        check(() -> global.close());
        System.out.println(global.allocate(2).scope().isAlive() + " " + auto.allocate(2).scope().isAlive());
    }
}
