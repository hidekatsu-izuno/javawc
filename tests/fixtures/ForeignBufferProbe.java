import java.lang.foreign.Arena;
import java.lang.foreign.MemorySegment;
import java.nio.Buffer;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.CharBuffer;
import java.nio.DoubleBuffer;
import java.nio.FloatBuffer;
import java.nio.IntBuffer;
import java.nio.LongBuffer;
import java.nio.ShortBuffer;
import java.util.Arrays;
import static java.lang.foreign.ValueLayout.JAVA_BYTE;

public class ForeignBufferProbe {
    private static void describe(MemorySegment segment, Object data) {
        System.out.println(segment.address() + " " + segment.byteSize() + " "
                + segment.isReadOnly() + " " + segment.isNative() + " "
                + (segment.heapBase().orElse(null) == data));
        System.out.println(Arrays.toString(segment.toArray(JAVA_BYTE)));
    }

    private static void primitiveArrayViews() {
        CharBuffer chars = CharBuffer.wrap(new char[] {0, 1, 'A', 'B', 4});
        ShortBuffer shorts = ShortBuffer.wrap(new short[] {0, 1, -2, 3, 4});
        IntBuffer ints = IntBuffer.allocate(5).put(2, 0x12345678).put(3, -3);
        LongBuffer longs = LongBuffer.wrap(new long[] {0, 1, 2, 1L << 40, 4});
        FloatBuffer floats = FloatBuffer.wrap(new float[] {0, 1, -2.5f, 3, 4});
        DoubleBuffer doubles = DoubleBuffer.wrap(new double[] {0, 1, 2, 3.25, 4});
        Buffer[] views = {
            chars.slice(1, 3).position(1), shorts.slice(1, 3).position(1),
            ints.slice(1, 3).position(1), longs.slice(1, 3).position(1),
            floats.slice(1, 3).position(1), doubles.slice(1, 3).position(1)
        };
        for (Buffer view : views) {
            MemorySegment segment = MemorySegment.ofBuffer(view);
            describe(segment, view.array());
            System.out.println(segment.maxByteAlignment() + " " + view.position() + " " + view.limit());
            try {
                segment.asByteBuffer();
                throw new AssertionError();
            } catch (UnsupportedOperationException expected) {
                System.out.println("non-byte-array" + " " + expected.getMessage());
            }
            segment.fill((byte) 0);
        }
        System.out.println((int) chars.get(2) + " " + shorts.get(2) + " " + ints.get(2)
                + " " + longs.get(3) + " " + floats.get(2) + " " + doubles.get(3));
        MemorySegment readOnly = MemorySegment.ofBuffer(ints.position(2).asReadOnlyBuffer());
        ints.put(2, 0x11223344);
        describe(readOnly, ints.array());
        System.out.println(readOnly.heapBase().isEmpty());
        describe(MemorySegment.ofBuffer(ints.position(ints.limit())), ints.array());
        try {
            MemorySegment.ofBuffer(CharBuffer.wrap("ABC"));
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println("sequence" + " " + expected.getMessage());
        }
    }

    private static void byteBackedViews(ByteBuffer owner) {
        ByteBuffer bytes = owner.position(3).slice();
        Buffer[] views = {
            bytes.asCharBuffer().position(1),
            bytes.asShortBuffer().slice(2, 5),
            bytes.asIntBuffer().position(2).slice().position(1),
            bytes.asLongBuffer().position(1).asReadOnlyBuffer(),
            bytes.asFloatBuffer().duplicate().limit(3),
            bytes.asDoubleBuffer().position(1).limit(2)
        };
        for (Buffer view : views) {
            MemorySegment segment = MemorySegment.ofBuffer(view);
            MemorySegment base = MemorySegment.ofBuffer(bytes);
            long offset = segment.address() - base.address();
            System.out.println("typed " + offset + " " + segment.byteSize() + " "
                    + segment.isNative() + " " + segment.isReadOnly());
            if (!segment.isReadOnly()) segment.set(JAVA_BYTE, 0, (byte) 53);
            System.out.println(segment.get(JAVA_BYTE, 0) + " " + bytes.get((int) offset));
        }
    }

    private static void typedViews() throws InterruptedException {
        ByteBuffer bytes;
        IntBuffer words;
        java.nio.CharBuffer chars;
        IntBuffer destination = ByteBuffer.allocateDirect(12).asIntBuffer();
        try (Arena arena = Arena.ofConfined()) {
            bytes = arena.allocate(24, 8).asByteBuffer();
            words = bytes.asIntBuffer().position(1).slice().limit(3);
            words.put(0, 0x00410042).put(1, 123).put(2, 456);
            chars = bytes.asCharBuffer().slice(2, 2).asReadOnlyBuffer();
            System.out.println(chars.toString() + " " + bytes.getInt(8));
            destination.put(words.duplicate());
            System.out.println(destination.get(1) + " " + destination.get(2));
            IntBuffer reverse = bytes.duplicate().order(ByteOrder.LITTLE_ENDIAN).asIntBuffer();
            reverse.put(2, words, 0, 2);
            System.out.println(reverse.get(2) + " " + reverse.get(3));
            Thread other = new Thread(() -> {
                try {
                    words.duplicate().get(0);
                    System.out.println("unexpected typed access");
                } catch (WrongThreadException expected) {
                    System.out.println("typed-wrong-thread" + " " + expected.getMessage());
                }
            });
            other.start();
            other.join();
        }
        System.out.println("closed view " + MemorySegment.ofBuffer(words).scope().isAlive());
        // Creating another view does not itself read storage.
        System.out.println(bytes.asIntBuffer().capacity() + " " + words.duplicate().capacity());
        try {
            words.get(0);
            throw new AssertionError();
        } catch (IllegalStateException closed) {
            System.out.println("closed-int" + " " + closed.getMessage());
        }
        try {
            chars.get(0);
            throw new AssertionError();
        } catch (IllegalStateException closed) {
            System.out.println("closed-char" + " " + closed.getMessage());
        }
        try {
            destination.clear().put(words);
            throw new AssertionError();
        } catch (IllegalStateException closed) {
            System.out.println("closed-source" + " " + closed.getMessage());
        }
        try {
            words.put(destination.clear());
            throw new AssertionError();
        } catch (IllegalStateException closed) {
            System.out.println("closed-destination" + " " + closed.getMessage());
        }
    }

    private static void directViews() {
        ByteBuffer root = ByteBuffer.allocateDirect(12);
        // Create views before the first conversion. All must share the base.
        ByteBuffer dup = root.duplicate();
        ByteBuffer window = root.slice(2, 8).position(1).limit(7).slice();
        window.position(1).limit(4);
        ByteBuffer readOnly = window.asReadOnlyBuffer();
        MemorySegment part = MemorySegment.ofBuffer(window);
        MemorySegment full = MemorySegment.ofBuffer(root);
        MemorySegment ro = MemorySegment.ofBuffer(readOnly);
        System.out.println(part.isNative() + " " + part.isMapped() + " "
                + part.heapBase().isPresent() + " " + part.byteSize());
        System.out.println((part.address() - full.address()) + " "
                + (ro.address() == part.address()) + " " + ro.isReadOnly());
        System.out.println(part.equals(full.asSlice(4, 3)) + " "
                + part.scope().equals(full.scope()));
        part.fill((byte) 12);
        dup.put(4, (byte) 31);
        System.out.println(Arrays.toString(ro.toArray(JAVA_BYTE)));
        System.out.println(window.position() + " " + window.limit());
        ByteBuffer roundTrip = part.asByteBuffer();
        System.out.println(roundTrip.isDirect() + " " + roundTrip.hasArray()
                + " " + roundTrip.position() + " " + roundTrip.limit());
        roundTrip.put(1, (byte) -9);
        System.out.println(root.get(5) + " " + ro.asByteBuffer().get(1));
        System.out.println(MemorySegment.ofBuffer(roundTrip).address() == part.address());
        System.out.println(MemorySegment.ofBuffer(ByteBuffer.allocateDirect(4)).address()
                != full.address());
    }

    private static void arenaViews() throws InterruptedException {
        ByteBuffer view;
        MemorySegment segment;
        try (Arena arena = Arena.ofConfined()) {
            MemorySegment owner = arena.allocate(12);
            ByteBuffer buffer = owner.asSlice(2, 8).asByteBuffer();
            view = buffer.position(1).slice().duplicate();
            segment = MemorySegment.ofBuffer(view);
            System.out.println((segment.scope() == owner.scope()) + " "
                    + (segment.address() - owner.address()) + " " + segment.byteSize());
            view.putInt(0, 0x10203040);
            System.out.println(owner.get(JAVA_BYTE, 3) + " " + owner.get(JAVA_BYTE, 6));
            owner.set(JAVA_BYTE, 3, (byte) 0x78);
            System.out.println(view.asReadOnlyBuffer().getInt(0));
            Thread other = new Thread(() -> {
                try {
                    view.get(0);
                    System.out.println("unexpected access");
                } catch (WrongThreadException expected) {
                    System.out.println("wrong-thread" + " " + expected.getMessage());
                }
            });
            other.start();
            other.join();
        }
        System.out.println(segment.scope().isAlive() + " " + view.capacity());
        try {
            view.get(0);
            throw new AssertionError();
        } catch (IllegalStateException closed) {
            System.out.println("closed-get" + " " + closed.getMessage());
        }
        try {
            view.putInt(0, 1);
            throw new AssertionError();
        } catch (IllegalStateException closed) {
            System.out.println("closed-put" + " " + closed.getMessage());
        }
        try {
            view.get(new byte[2]);
            throw new AssertionError();
        } catch (IllegalStateException closed) {
            System.out.println("closed-bulk" + " " + closed.getMessage());
        }
    }

    public static void main(String[] args) throws InterruptedException {
        primitiveArrayViews();
        directViews();
        typedViews();
        byteBackedViews(ByteBuffer.allocate(40));
        byteBackedViews(ByteBuffer.allocateDirect(40));
        arenaViews();
        byte[] data = {11, 22, 33, 44, 55, 66, 77, 88};
        ByteBuffer original = ByteBuffer.wrap(data, 1, 6);
        original.mark().position(2);
        MemorySegment full = MemorySegment.ofBuffer(original);
        describe(full, data);
        System.out.println(original.position() + " " + original.limit());
        original.reset();
        System.out.println(original.position());
        original.clear();
        describe(full, data);

        ByteBuffer slice = original.slice(1, 6).position(1).slice();
        slice.position(1).limit(4).order(ByteOrder.LITTLE_ENDIAN);
        MemorySegment part = MemorySegment.ofBuffer(slice);
        describe(part, data);
        part.set(JAVA_BYTE, 0, (byte) -7);
        System.out.println(slice.get(1) + " " + original.get(3));
        slice.put(2, (byte) -8);
        System.out.println(part.get(JAVA_BYTE, 1));
        System.out.println(part.scope().equals(MemorySegment.ofArray(data).scope()));
        System.out.println(part.equals(full.asSlice(1, 3)));

        ByteBuffer readOnly = slice.asReadOnlyBuffer();
        MemorySegment ro = MemorySegment.ofBuffer(readOnly);
        describe(ro, data);
        System.out.println(ro.equals(part) + " " + ro.scope().equals(part.scope()));
        part.set(JAVA_BYTE, 2, (byte) 99);
        System.out.println(ro.get(JAVA_BYTE, 2));
        try {
            ro.set(JAVA_BYTE, 0, (byte) 1);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println("readonly" + " " + expected.getMessage());
        }

        ByteBuffer roundTrip = ro.asByteBuffer();
        System.out.println(roundTrip.position() + " " + roundTrip.limit() + " "
                + roundTrip.capacity() + " " + roundTrip.isReadOnly());
        describe(MemorySegment.ofBuffer(roundTrip), data);
        slice.position(slice.limit());
        describe(MemorySegment.ofBuffer(slice), data);
        ByteBuffer allocated = ByteBuffer.allocate(3);
        MemorySegment.ofBuffer(allocated).fill((byte) 42);
        System.out.println(allocated.get(2) + " " + allocated.position());
        try {
            MemorySegment.ofBuffer(null);
            throw new AssertionError();
        } catch (NullPointerException expected) {
            System.out.println("null" + " " + expected.getMessage());
        }
    }
}
