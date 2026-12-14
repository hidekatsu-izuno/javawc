import java.lang.foreign.Arena;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.SegmentAllocator;
import java.nio.charset.Charset;
import java.util.Arrays;
import static java.lang.foreign.ValueLayout.JAVA_BYTE;
import static java.nio.charset.StandardCharsets.*;

public class ForeignStringProbe {
    static void check(Runnable action) {
        try {
            action.run();
            System.out.println("ok");
        } catch (RuntimeException error) {
            System.out.println(error.getClass().getName());
        }
    }

    static void roundTrip(SegmentAllocator allocator, Charset charset) {
        String text = "Aéあ😀";
        MemorySegment allocated = allocator.allocateFrom(text, charset);
        System.out.println(charset.name() + " " + allocated.byteSize() + " "
                + Arrays.toString(allocated.toArray(JAVA_BYTE)));
        System.out.println(allocated.asReadOnly().getString(0, charset));
        byte[] bytes = new byte[(int)allocated.byteSize() + 4];
        Arrays.fill(bytes, (byte)-1);
        MemorySegment part = MemorySegment.ofArray(bytes).asSlice(2);
        part.setString(1, text, charset);
        System.out.println(part.getString(1, charset) + " " + Arrays.toString(bytes));
        System.out.println(allocator.allocateFrom("ab\0cd", charset).getString(0, charset));
        var empty = allocator.allocateFrom("", charset);
        System.out.println(empty.byteSize() + " " + empty.getString(0, charset).length());
        check(() -> allocated.asSlice(0, allocated.byteSize()-1).getString(0, charset));
    }

    public static void main(String[] args) {
        Arena arena = Arena.ofConfined();
        for (Charset charset : new Charset[]{UTF_8, ISO_8859_1, US_ASCII, UTF_16, UTF_16LE, UTF_16BE,
                UTF_32, UTF_32LE, UTF_32BE}) {
            roundTrip(arena, charset);
        }
        MemorySegment data = arena.allocateFrom("héllo");
        System.out.println(data.getString(0) + " " + data.byteSize());
        data.setString(1, "日本語".substring(0, 1));
        System.out.println(data.getString(0));
        System.out.println(data.getString(1, Charset.forName("utf8")));
        MemorySegment shortBuffer = MemorySegment.ofArray(new byte[]{1,2,3,4,5});
        check(() -> shortBuffer.setString(3, "hi"));
        System.out.println(Arrays.toString(shortBuffer.toArray(JAVA_BYTE)));
        check(() -> shortBuffer.setString(4, "abc"));
        System.out.println(Arrays.toString(shortBuffer.toArray(JAVA_BYTE)));
        Charset unsupported = Charset.forName("windows-1252");
        check(() -> data.getString(0, unsupported));
        check(() -> data.setString(0, "bad", unsupported));
        check(() -> arena.allocateFrom("bad", unsupported));
        check(() -> data.getString(-1));
        check(() -> data.getString(Long.MAX_VALUE));
        check(() -> data.getString(0, null));
        check(() -> data.setString(0, null));
        check(() -> data.setString(0, "ok", null));
        check(() -> data.asReadOnly().setString(0, "ok"));
        check(() -> arena.allocateFrom((String)null));
        check(() -> arena.allocateFrom("x", (Charset)null));
        MemorySegment source = MemorySegment.ofArray(new byte[20]);
        var allocator = SegmentAllocator.slicingAllocator(source);
        System.out.println(allocator.allocateFrom("abcd").getString(0));
        System.out.println(allocator.allocateFrom("xyz", UTF_16LE).getString(0, UTF_16LE));
        System.out.println(Arrays.toString(source.toArray(JAVA_BYTE)));
        arena.close();
        check(() -> data.getString(0));
        check(() -> data.setString(0, "end"));
    }
}
