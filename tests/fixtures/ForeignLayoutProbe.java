import java.lang.foreign.MemoryLayout;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.ValueLayout;
import java.nio.ByteOrder;
import java.util.Arrays;
import static java.lang.foreign.ValueLayout.*;

public class ForeignLayoutProbe {
    private static void describe(ValueLayout layout) {
        System.out.println(layout.carrier().getName() + " " + layout.byteSize() + " "
                + layout.byteAlignment() + " " + layout.order());
    }

    private static void roundTrip(ByteOrder order) {
        byte[] bytes = new byte[38];
        MemorySegment s = MemorySegment.ofArray(bytes).asSlice(2, 34);
        var ints = JAVA_INT.withByteAlignment(1).withOrder(order);
        var longs = JAVA_LONG_UNALIGNED.withOrder(order);
        var chars = JAVA_CHAR_UNALIGNED.withOrder(order);
        var shorts = JAVA_SHORT_UNALIGNED.withOrder(order);
        var floats = JAVA_FLOAT_UNALIGNED.withOrder(order);
        var doubles = JAVA_DOUBLE_UNALIGNED.withOrder(order);
        describe(ints);
        s.set(JAVA_BOOLEAN, 0, true);
        s.setAtIndex(JAVA_BYTE, 1, (byte)-101);
        s.setAtIndex(chars, 1, (char)0xff32);
        s.setAtIndex(shorts, 2, (short)-9000);
        s.set(ints, 6, 0xfedcba98);
        s.set(longs, 10, 0xfedcba9876543210L);
        s.set(floats, 18, -0.0f);
        s.set(doubles, 22, -12.75);
        s.set(ints, 30, Integer.MIN_VALUE);
        System.out.println(Arrays.toString(bytes));
        System.out.println(s.getAtIndex(JAVA_BOOLEAN, 0) + " " + s.get(JAVA_BYTE, 1));
        System.out.println((int)s.get(chars, 2) + " " + s.get(shorts, 4));
        System.out.println(s.get(ints, 6) + " " + s.get(longs, 10));
        System.out.println(Float.floatToRawIntBits(s.get(floats, 18)));
        System.out.println(Double.doubleToRawLongBits(s.get(doubles, 22)));
        MemorySegment block = s.asSlice(1, 32);
        System.out.println(Arrays.toString(block.toArray(ints)));
        System.out.println(Arrays.toString(block.toArray(longs)));
        System.out.println(Arrays.toString(block.toArray(shorts)));
        System.out.println((int)block.toArray(chars)[1]);
        System.out.println(s.asSlice(18, 4).toArray(floats)[0]);
        System.out.println(s.asSlice(22, 8).toArray(doubles)[0]);
        block.setAtIndex(ints, 2, 0x12345678);
        block.setAtIndex(longs, 3, Long.MIN_VALUE);
        block.setAtIndex(floats, 0, 1.5f);
        block.setAtIndex(doubles, 2, Double.POSITIVE_INFINITY);
        System.out.println(block.getAtIndex(ints, 2) + " " + block.getAtIndex(longs, 3));
        System.out.println(block.getAtIndex(floats, 0) + " " + block.getAtIndex(doubles, 2));
        System.out.println(Arrays.toString(bytes));
        int fbits = 0x7fc12345;
        long dbits = 0x7ff8123456789abcL;
        block.set(floats, 0, Float.intBitsToFloat(fbits));
        block.set(doubles, 4, Double.longBitsToDouble(dbits));
        System.out.println(Float.floatToRawIntBits(block.get(floats, 0)) == fbits);
        System.out.println(Double.doubleToRawLongBits(block.get(doubles, 4)) == dbits);
        System.out.println(Arrays.toString(block.asSlice(0, 12).toArray(JAVA_BYTE)));
    }

    private static String message(Exception ex, byte[] data) {
        String text = ex.getMessage();
        return text == null ? null : text.replace(data.toString(), "[B@id");
    }

    public static void main(String[] args) {
        for (ValueLayout layout : new ValueLayout[]{JAVA_BOOLEAN, JAVA_BYTE, JAVA_CHAR, JAVA_SHORT,
            JAVA_INT, JAVA_LONG, JAVA_FLOAT, JAVA_DOUBLE, JAVA_CHAR_UNALIGNED, JAVA_SHORT_UNALIGNED,
            JAVA_INT_UNALIGNED, JAVA_LONG_UNALIGNED, JAVA_FLOAT_UNALIGNED, JAVA_DOUBLE_UNALIGNED}) {
            describe(layout);
        }
        roundTrip(ByteOrder.BIG_ENDIAN);
        roundTrip(ByteOrder.LITTLE_ENDIAN);
        MemoryLayout layout = JAVA_INT;
        System.out.println(layout.withByteAlignment(1L << 33).byteAlignment());
        byte[] data = {2, 0, 0, 0, 0};
        var s = MemorySegment.ofArray(data);
        System.out.println(s.toString().replace(data.toString(), "[B@id"));
        System.out.println(MemorySegment.NULL);
        System.out.println(s.get(JAVA_BOOLEAN, 0));
        try { s.get(JAVA_INT, 0); } catch (IllegalArgumentException ex) { System.out.println("align" + " " + message(ex, data)); }
        try { s.get(JAVA_INT, -1); } catch (IndexOutOfBoundsException ex) { System.out.println("bounds" + " " + message(ex, data)); }
        try { s.set(JAVA_INT_UNALIGNED, 2, 1); } catch (IndexOutOfBoundsException ex) { System.out.println("end" + " " + message(ex, data)); }
        try { s.getAtIndex(JAVA_INT_UNALIGNED, Long.MAX_VALUE); } catch (IndexOutOfBoundsException ex) { System.out.println("index" + " " + message(ex, data)); }
        try { s.asReadOnly().set(JAVA_INT_UNALIGNED, 0, 1); } catch (IllegalArgumentException ex) { System.out.println("readonly" + " " + message(ex, data)); }
        try { s.toArray(JAVA_INT_UNALIGNED); } catch (IllegalStateException ex) { System.out.println("size" + " " + message(ex, data)); }
        try { JAVA_INT.withByteAlignment(3); } catch (IllegalArgumentException ex) { System.out.println("invalid" + " " + message(ex, data)); }
        try { JAVA_LONG.withOrder(null); } catch (NullPointerException ex) { System.out.println("null" + " " + message(ex, data)); }
        var aligned = JAVA_INT.withByteAlignment(8).withName("named").withOrder(ByteOrder.BIG_ENDIAN);
        try { s.get(aligned, 1); } catch (IllegalArgumentException ex) { System.out.println("named" + " " + message(ex, data)); }
        try { s.getAtIndex(aligned, 0); } catch (IllegalArgumentException ex) { System.out.println("indexed" + " " + message(ex, data)); }
        try { s.asSlice(1).toArray(aligned); } catch (IllegalArgumentException ex) { System.out.println("wide" + " " + message(ex, data)); }
        try { s.asSlice(1).toArray(JAVA_INT); } catch (IllegalArgumentException ex) { System.out.println("array" + " " + message(ex, data)); }
        try { s.asSlice(1, 2).get(JAVA_INT, 0); } catch (IndexOutOfBoundsException ex) { System.out.println("short" + " " + message(ex, data)); }
        System.out.println(Arrays.toString(s.toArray(JAVA_BYTE)));
    }
}
