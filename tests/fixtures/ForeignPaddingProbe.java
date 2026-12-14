import java.lang.foreign.Arena;
import java.lang.foreign.MemoryLayout;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.PaddingLayout;
import java.lang.foreign.ValueLayout;

public class ForeignPaddingProbe {
    static void describe(MemoryLayout layout) {
        System.out.println(layout.byteSize() + ":" + layout.byteAlignment() + ":" +
                layout.name().orElse("<absent>") + ":" + layout + ":" + layout.hashCode());
    }

    static void compare(PaddingLayout a, Object b) {
        System.out.println(a.equals(b) + ":" + ((Object) a).equals(b));
    }

    static void invalidSize(long size) {
        try {
            MemoryLayout.paddingLayout(size);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
    }

    static void invalidAlignment(PaddingLayout layout, long alignment) {
        try {
            layout.withByteAlignment(alignment);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
    }

    public static void main(String[] args) {
        PaddingLayout plain = MemoryLayout.paddingLayout(3);
        PaddingLayout named = plain.withName("a(b)%").withByteAlignment(8);
        describe(plain);
        describe(named);
        describe(named.withoutName());
        describe(named.withName(""));
        describe(named.withByteAlignment(1));
        describe(MemoryLayout.paddingLayout(Long.MAX_VALUE)
                .withByteAlignment(1L << 62).withName("境界"));
        System.out.println(plain.withoutName() == plain);
        System.out.println(plain.withByteAlignment(1) == plain);

        MemoryLayout layout = plain;
        MemoryLayout copy = layout.withName("a(b)%").withByteAlignment(8);
        describe(copy);
        describe(copy.withoutName());
        System.out.println(copy instanceof PaddingLayout);
        compare(plain, plain);
        compare(plain, MemoryLayout.paddingLayout(3));
        compare(plain, MemoryLayout.paddingLayout(4));
        compare(plain, plain.withName(""));
        compare(plain, plain.withByteAlignment(2));
        compare(plain, ValueLayout.JAVA_BYTE);
        compare(plain, null);
        compare(named, copy);
        compare(named, plain.withByteAlignment(8).withName(new String("a(b)%")));
        compare(named, named.withName("other"));
        compare(named, named.withoutName());

        invalidSize(0);
        invalidSize(-1);
        invalidSize(Long.MIN_VALUE);
        invalidAlignment(plain, 0);
        invalidAlignment(plain, 3);
        invalidAlignment(plain, -1);
        invalidAlignment(plain, Long.MIN_VALUE);
        try {
            plain.withName(null);
            throw new AssertionError();
        } catch (NullPointerException expected) {
            System.out.println("null name");
        }
        try (Arena arena = Arena.ofConfined()) {
            MemorySegment segment = arena.allocate(named);
            System.out.println(segment.byteSize() + ":" + (segment.address() % 8));
            System.out.println(segment.asSlice(0, named).byteSize());
        }
    }
}
