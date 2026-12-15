import java.io.InputStream;
import java.lang.foreign.Arena;
import java.lang.foreign.FunctionDescriptor;
import java.lang.invoke.MethodHandles;
import java.lang.foreign.MemoryLayout;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.ValueLayout;
import java.lang.foreign.SegmentAllocator;
import java.lang.foreign.SequenceLayout;
import static java.lang.foreign.MemoryLayout.PathElement.*;
import java.util.Arrays;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;

public class ForeignArchiveProbe {
    public static void main(String[] args) throws Throwable {
        try (InputStream in = ForeignArchiveProbe.class.getResourceAsStream("/records.bin")) {
            ByteBuffer input = ByteBuffer.wrap(in.readAllBytes());
            MemorySegment archive = MemorySegment.ofBuffer(input);
            int count = input.get() & 0xff;
            MemorySegment records = MemorySegment.ofBuffer(input);
            var format = MemoryLayout.sequenceLayout(count, NetworkDecoder.RECORD).withName("records");
            var file = MemoryLayout.structLayout(ValueLayout.JAVA_BYTE.withName("count"), format);
            if (file.byteSize() != input.capacity() || file.byteOffset(groupElement("records")) != input.position())
                throw new AssertionError();
            if (file.select(groupElement("records"), sequenceElement(), groupElement("data"), groupElement("word"))
                    != NetworkDecoder.WORD) throw new AssertionError();
            if (format.byteSize() != records.byteSize()) throw new IllegalArgumentException();
            System.out.println(format.name().get() + " " + format.elementLayout().name().get());
            NetworkDecoder network = new NetworkDecoder(format);
            Decoder decoder = network;
            var signature = FunctionDescriptor.of(NetworkDecoder.WORD, format)
                    .appendArgumentLayouts(ValueLayout.JAVA_LONG);
            var read = MethodHandles.lookup().findVirtual(NetworkDecoder.class, "read", signature.toMethodType());
            var scale = NetworkDecoder.RECORD.scaleHandle();
            MemoryLayout.PathElement[] word = {
                groupElement("records"), sequenceElement(), groupElement("data"), groupElement("word")
            };
            var offset = file.byteOffsetHandle(word);
            var slice = file.sliceHandle(word);
            MemoryLayout.PathElement[] octet = {
                groupElement("records"), sequenceElement(), groupElement("data"), groupElement("bytes"),
                sequenceElement()
            };
            var byteOffset = file.byteOffsetHandle(octet);
            var byteSlice = file.sliceHandle(octet);
            long total = 0;
            for (int i = 0; i < count; i++) {
                int value = (int) read.invokeExact(network, records, (long) i);
                if (value != decoder.read(records, i)) throw new AssertionError();
                long start = (long) scale.invokeExact((long) input.position(), (long) i);
                if ((long) offset.invokeExact(0L, (long) i) != start) throw new AssertionError("record offset");
                MemorySegment field = (MemorySegment) slice.invokeExact(archive, 0L, (long) i);
                if (field.byteSize() != NetworkDecoder.WORD.byteSize() || field.address() != start
                        || field.get(NetworkDecoder.WORD, 0) != value) throw new AssertionError("record slice");
                int decoded = 0;
                for (long j = 0; j < field.byteSize(); j++) {
                    long position = (long) byteOffset.invokeExact(0L, (long) i, j);
                    MemorySegment part = (MemorySegment) byteSlice.invokeExact(archive, 0L, (long) i, j);
                    if (position != start + j || part.address() != position || part.byteSize() != 1)
                        throw new AssertionError("octet slice");
                    decoded = (decoded << 8) | (part.get(ValueLayout.JAVA_BYTE, 0) & 0xff);
                }
                if (decoded != value) throw new AssertionError("octet order");
                total += value;
            }
            long streamed = records.elements(NetworkDecoder.RECORD)
                    .mapToLong(record -> record.get(NetworkDecoder.WORD, 0))
                    .sum();
            if (streamed != total) throw new AssertionError("record traversal");
            System.out.println(count + " " + total + " " + input.position());
            ByteBuffer transferred;
            try (Arena arena = Arena.ofConfined()) {
                var pool = SegmentAllocator.slicingAllocator(arena.allocate(128, 8));
                MemorySegment label = pool.allocateFrom("記録");
                MemorySegment nativeRecords = pool.allocateFrom(ValueLayout.JAVA_INT, records,
                        NetworkDecoder.WORD, 0, count);
                int[] values = new int[count];
                MemorySegment.copy(nativeRecords, ValueLayout.JAVA_INT, 0, values, 0, count);
                network.verifyNativeRecords(nativeRecords, values);
                System.out.println(label.getString(0) + " " + Arrays.toString(values));
                // Decode through a primitive array shared with a sliced NIO buffer.
                MemorySegment heapRecords = MemorySegment.ofArray(values);
                if (heapRecords.mismatch(nativeRecords) != -1) throw new AssertionError();
                var tail = java.nio.IntBuffer.wrap(values).position(1).slice();
                MemorySegment windowed = MemorySegment.ofBuffer(tail);
                if (windowed.address() != 4 || windowed.heapBase().get() != values)
                    throw new AssertionError();
                tail.put(0, 123);
                if (heapRecords.getAtIndex(ValueLayout.JAVA_INT, 1) != 123) throw new AssertionError();
                MemorySegment.copy(records, NetworkDecoder.WORD, 4,
                        windowed, ValueLayout.JAVA_INT, 0, count - 1);
                if (tail.get(0) != decoder.read(records, 1)) throw new AssertionError();
                long heapSum = heapRecords.elements(ValueLayout.JAVA_INT)
                        .mapToLong(element -> element.get(ValueLayout.JAVA_INT, 0)).sum();
                if (heapSum != total) throw new AssertionError("heap record traversal");
                System.out.println("heap " + heapSum);
                MemorySegment direct = arena.allocate(format.withByteAlignment(8));
                if (SegmentAllocator.prefixAllocator(direct) != direct) throw new AssertionError();
                direct.copyFrom(records);
                var address = ValueLayout.ADDRESS.withTargetLayout(format);
                MemorySegment table = arena.allocateFrom(address, direct);
                MemorySegment alias = table.get(address, 0);
                if (alias.byteSize() != records.byteSize() || !alias.equals(direct)) throw new AssertionError();
                if ((int) read.invokeExact(network, alias, 0L) != decoder.read(records, 0))
                    throw new AssertionError();
                transferred = direct.asByteBuffer();
                System.out.println(transferred.isDirect() + " " + decoder.read(direct, count - 1));
                // Close a temporary view while the original allocation is live.
                ByteBuffer borrowed;
                try (Arena request = Arena.ofConfined()) {
                    var raw = table.get(ValueLayout.ADDRESS, 0);
                    MemorySegment window = raw.reinterpret(format.byteSize(), request,
                            released -> System.out.println("released " + decoder.read(released, 0)));
                    borrowed = window.asByteBuffer();
                    borrowed.putInt(0, 321);
                    System.out.println(decoder.read(alias, 0) + " " + decoder.read(records, 0));
                }
                try {
                    borrowed.getInt(0);
                    throw new AssertionError();
                } catch (IllegalStateException expected) {
                    System.out.println("request closed " + transferred.getInt(0));
                }
            }
            try {
                transferred.getInt(0);
                throw new AssertionError();
            } catch (IllegalStateException expected) {
                System.out.println("closed");
            }
            records.set(NetworkDecoder.WORD, 0, 123);
            System.out.println(input.getInt());
            try {
                decoder.read(records, count);
                throw new AssertionError();
            } catch (IllegalArgumentException expected) {
                System.out.println("past layout");
            }
            try {
                int unexpected = (int) read.invokeExact(network, records, (long) count);
                throw new AssertionError(unexpected);
            } catch (IllegalArgumentException expected) {
                System.out.println("past layout via handle");
            }
            try {
                long unexpected = (long) offset.invokeExact(0L, (long) count);
                throw new AssertionError(unexpected);
            } catch (IndexOutOfBoundsException expected) {
                System.out.println("past record offset");
            }
            try {
                MemorySegment unexpected = (MemorySegment) slice.invokeExact(archive, 0L, (long) count);
                throw new AssertionError(unexpected);
            } catch (IndexOutOfBoundsException expected) {
                System.out.println("past record slice");
            }
            try {
                // Still within the file, but outside the first record.
                long unexpected = (long) byteOffset.invokeExact(0L, 0L, NetworkDecoder.WORD.byteSize());
                throw new AssertionError(unexpected);
            } catch (IndexOutOfBoundsException expected) {
                System.out.println("past octet");
            }
            try {
                records.get(NetworkDecoder.WORD, format.byteSize());
                throw new AssertionError();
            } catch (IndexOutOfBoundsException expected) {
                System.out.println("end of records");
            }
        }
    }
}

interface Decoder {
    int read(MemorySegment records, long index);
}

final class NetworkDecoder implements Decoder {
    static final ValueLayout.OfInt WORD = ValueLayout.JAVA_INT_UNALIGNED.withOrder(ByteOrder.BIG_ENDIAN).withName("word");
    static final MemoryLayout RECORD = MemoryLayout.structLayout(
        MemoryLayout.unionLayout(WORD, MemoryLayout.sequenceLayout(4, ValueLayout.JAVA_BYTE).withName("bytes"))
            .withName("data")).withName("record");
    private final SequenceLayout layout;
    NetworkDecoder(SequenceLayout layout) { this.layout = layout; }
    // In executable archives this decoder and records.bin live in the nested
    // library. Resolve the runtime singleton from that class loader and read
    // the caller's confined arena slice at its nonzero allocation offset.
    @SuppressWarnings("removal")
    void verifyNativeRecords(MemorySegment records, int[] values) throws Exception {
        ClassLoader loader = NetworkDecoder.class.getClassLoader();
        Class<?> type = loader.loadClass("sun.misc.Unsafe");
        if (type != sun.misc.Unsafe.class) throw new AssertionError("runtime class identity");
        try (InputStream resource = loader.getResourceAsStream("sun/misc/Unsafe.class")) {
            if (resource == null) throw new AssertionError("runtime class resource");
            byte[] header = resource.readNBytes(8);
            if (header.length != 8 || ByteBuffer.wrap(header).getInt() != 0xcafebabe
                    || ByteBuffer.wrap(header).getShort(6) != 69)
                throw new AssertionError("Java 25 class header");
        }
        var field = type.getDeclaredField("theUnsafe");
        field.setAccessible(true);
        var unsafe = (sun.misc.Unsafe) field.get(null);
        for (int i = 0; i < values.length; i++) {
            if (unsafe.getInt(records.address() + 4L * i) != values[i])
                throw new AssertionError("native record " + i);
        }
        int[] copy = new int[values.length];
        unsafe.copyMemory(null, records.address(), copy, unsafe.arrayBaseOffset(int[].class), records.byteSize());
        if (!Arrays.equals(values, copy)) throw new AssertionError("native array copy");
    }

    public int read(MemorySegment records, long index) {
        long offset = layout.byteOffset(sequenceElement(index), groupElement("data"), groupElement("word"));
        if (offset != WORD.scale(0, index)) throw new AssertionError();
        return records.get(WORD, offset);
    }
}
