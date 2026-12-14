import java.lang.foreign.*;
import java.nio.ByteOrder;
import static java.lang.foreign.ValueLayout.*;

public class ForeignValueNameProbe {
    static void check(Runnable action) {
        try { action.run(); }
        catch (RuntimeException e) { System.out.println(e.getClass().getName()); }
    }
    static void inspect(ValueLayout v) {
        ValueLayout named = v.withName("フィールド").withByteAlignment(16).withOrder(ByteOrder.BIG_ENDIAN);
        MemoryLayout other = v.withOrder(ByteOrder.BIG_ENDIAN).withByteAlignment(16).withName(new String("フィールド"));
        System.out.println(v + " " + named + " " + named.withoutName() + " " + v.withName(""));
        System.out.println(v.name().isPresent() + " " + named.name().get() + " " + v.withName("").name().isPresent());
        System.out.println(named.equals(other) + " " + other.equals(named) + " " + (named.hashCode() == other.hashCode()));
        System.out.println(v.equals(v.withName("")) + " " + named.equals(named.withName("x")) + " "
            + v.equals(v.withOrder(ByteOrder.BIG_ENDIAN)) + " " + named.equals(null) + " " + named.equals("x"));
        System.out.println((v == v.withoutName()) + " " + (v == v.withOrder(v.order())) + " " + (v == v.withByteAlignment(v.byteAlignment())));
        System.out.println(named.scale(3, 17) + " " + other.withoutName().withName("x").name().get());
    }
    public static void main(String[] args) {
        for (ValueLayout layout : new ValueLayout[]{JAVA_BOOLEAN, JAVA_BYTE, JAVA_SHORT, JAVA_CHAR,
                JAVA_INT, JAVA_LONG, JAVA_FLOAT, JAVA_DOUBLE}) inspect(layout);
        var key = JAVA_INT.withName("key").withOrder(ByteOrder.BIG_ENDIAN).withByteAlignment(1);
        var record = MemorySegment.ofArray(new byte[9]);
        record.set(key, 1, 0x01234567);
        System.out.println(key + " " + record.get(key.withoutName(), 1));
        System.out.println(key.equals(JAVA_FLOAT_UNALIGNED.withOrder(ByteOrder.BIG_ENDIAN).withName("key")));
        check(() -> JAVA_BYTE.withName(null));
        check(() -> JAVA_INT.scale(-1, 0));
        check(() -> JAVA_INT.scale(0, -1));
        check(() -> JAVA_INT.scale(Long.MAX_VALUE, 1));
        check(() -> JAVA_INT.scale(0, Long.MAX_VALUE));
        System.out.println(JAVA_BYTE.scale(Long.MAX_VALUE, 0));
        System.out.println(MemoryLayout.paddingLayout(5).scale(1, 2));
        var empty = MemoryLayout.sequenceLayout(0, JAVA_INT);
        System.out.println(empty.scale(42, Long.MAX_VALUE));
        try (Arena arena = Arena.ofConfined()) {
            System.out.println(arena.allocate(empty, 4).byteSize());
        }
    }
}
