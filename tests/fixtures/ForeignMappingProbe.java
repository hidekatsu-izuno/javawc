import java.io.IOException;
import java.lang.foreign.Arena;
import java.lang.foreign.MemorySegment;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.MappedByteBuffer;
import java.nio.channels.FileChannel;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import static java.lang.foreign.ValueLayout.*;
import static java.nio.channels.FileChannel.MapMode.*;
import static java.nio.file.StandardOpenOption.*;

public class ForeignMappingProbe {
    interface Action {
        void run() throws IOException;
    }

    private static void attempt(String label, Action action) {
        try {
            action.run();
            System.out.println(label + " ok");
        } catch (Exception ex) {
            System.out.println(label + " " + ex.getClass().getName());
        }
    }

    private static void describe(String label, MemorySegment segment) {
        System.out.println(label + " " + segment.byteSize() + " " + segment.isNative()
                + " " + segment.isMapped() + " " + segment.isReadOnly()
                + " " + segment.heapBase().isEmpty() + " " + segment.scope().isAlive());
    }

    private static void sharing(Path path) throws IOException {
        Arena arena = Arena.ofConfined();
        MemorySegment shared;
        MemorySegment readOnly;
        MemorySegment privateView;
        MappedByteBuffer buffer;
        try (FileChannel writer = FileChannel.open(path, READ, WRITE);
             FileChannel reader = FileChannel.open(path, READ)) {
            writer.position(11);
            shared = writer.map(READ_WRITE, 3, 32, arena);
            readOnly = reader.map(READ_ONLY, 5, 28, arena);
            privateView = writer.map(PRIVATE, 3, 32, arena);
            buffer = writer.map(READ_WRITE, 1, 38);
            System.out.println("positions " + writer.position() + " " + reader.position());
            describe("shared", shared);
            describe("read only", readOnly);
            describe("private", privateView);
            System.out.println("scope " + (shared.scope() == arena.scope()) + " "
                    + (readOnly.scope() == arena.scope()) + " " + (privateView.scope() == arena.scope()));
            attempt("load", shared::load);
            // Page residency may change at any time. Check only whether the operation succeeds.
            attempt("loaded", shared::isLoaded);
            attempt("unload", shared::unload);
            shared.set(JAVA_BYTE, 2, (byte) 71);
            System.out.println("shared write " + readOnly.get(JAVA_BYTE, 0) + " "
                    + buffer.get(4) + " " + Files.readAllBytes(path)[5]);
            writer.write(ByteBuffer.wrap(new byte[] {72, 73}), 6);
            System.out.println("channel write " + shared.get(JAVA_BYTE, 3) + " " + readOnly.get(JAVA_BYTE, 2));
            privateView.set(JAVA_BYTE, 2, (byte) 99);
            shared.set(JAVA_BYTE, 2, (byte) 74);
            privateView.force();
            System.out.println("private write " + privateView.get(JAVA_BYTE, 2) + " "
                    + shared.get(JAVA_BYTE, 2) + " " + Files.readAllBytes(path)[5]);
        }

        // The channel is closed. The arena and the independently mapped buffer still own their views.
        buffer.position(2);
        buffer.limit(34);
        MemorySegment window = MemorySegment.ofBuffer(buffer);
        describe("buffer", window);
        MemorySegment duplicate = MemorySegment.ofBuffer(buffer.duplicate().position(5).limit(13));
        MemorySegment sliced = MemorySegment.ofBuffer(buffer.slice().position(3).limit(11));
        describe("duplicate", duplicate);
        describe("slice", sliced);
        System.out.println("offsets " + (duplicate.address() - window.address()) + " "
                + (sliced.address() - window.address()) + " " + buffer.position() + " " + buffer.limit());
        duplicate.set(JAVA_BYTE, 0, (byte) 81);
        System.out.println("duplicate write " + buffer.get(5) + " " + shared.get(JAVA_BYTE, 3)
                + " " + sliced.get(JAVA_BYTE, 0));
        buffer.put(6, (byte) 82);
        System.out.println("buffer write " + window.get(JAVA_BYTE, 4) + " " + shared.get(JAVA_BYTE, 4));
        MemorySegment roBuffer = MemorySegment.ofBuffer(buffer.asReadOnlyBuffer());
        describe("buffer read only", roBuffer);
        attempt("buffer readonly write", () -> roBuffer.fill((byte) 1));
        window.force();

        MemorySegment middle = shared.asSlice(8, 16);
        describe("middle", middle);
        describe("middle read only", middle.asReadOnly());
        ByteBuffer bytes = middle.asByteBuffer();
        System.out.println("buffer flags " + bytes.isDirect() + " " + (bytes instanceof MappedByteBuffer));
        ByteBuffer part = bytes.duplicate().position(2).limit(10).slice();
        MemorySegment back = MemorySegment.ofBuffer(part);
        describe("round trip", back);
        System.out.println("round trip scope " + (back.scope() == arena.scope()) + " "
                + (back.address() - shared.address()));
        part.order(ByteOrder.BIG_ENDIAN).putInt(0, 0x12345678);
        System.out.println(shared.get(JAVA_INT_UNALIGNED.withOrder(ByteOrder.BIG_ENDIAN), 10)
                + " " + window.get(JAVA_BYTE, 10));
        back.set(JAVA_BYTE, 1, (byte) 42);
        System.out.println("alias " + part.get(1) + " " + bytes.get(3) + " " + buffer.get(13));

        MemorySegment from = MemorySegment.ofArray(new byte[] {10, 11, 12, 13});
        middle.asSlice(0, 4).copyFrom(from);
        MemorySegment.copy(middle, 0, window, 12, 4);
        middle.asSlice(8, 4).fill((byte) 55);
        MemorySegment.copy(shared, 8, shared, 9, 7);
        middle.force();
        readOnly.force();
        shared.force();
        System.out.println("copy " + Arrays.toString(readOnly.asSlice(6, 12).toArray(JAVA_BYTE)));
        System.out.println("file " + Arrays.toString(Files.readAllBytes(path)));
        attempt("readonly set", () -> readOnly.set(JAVA_BYTE, 0, (byte) 1));
        attempt("readonly copy", () -> readOnly.copyFrom(from));
        attempt("readonly buffer", () -> readOnly.asByteBuffer().put(0, (byte) 1));
        // A page-relative start must not shorten the addressable tail.
        MemorySegment last = MemorySegment.ofAddress(shared.address() + 31).reinterpret(1);
        System.out.println("last " + last.get(JAVA_BYTE, 0) + " " + shared.get(JAVA_BYTE, 31));
        try (Arena borrow = Arena.ofShared()) {
            var borrowed = shared.asSlice(4, 2).reinterpret(borrow,
                    segment -> System.out.println("cleanup " + segment.get(JAVA_BYTE, 0)));
            System.out.println("borrow " + borrowed.get(JAVA_BYTE, 0));
        }
        // Exercise storage operations without changing the shared file.
        var ints = privateView.asByteBuffer().position(1).asIntBuffer().position(1);
        var typed = MemorySegment.ofBuffer(ints);
        typed.set(JAVA_BYTE, 0, (byte) 76);
        System.out.println("typed map " + typed.isMapped() + " " + (typed.scope() == arena.scope())
                + " " + (typed.address() - privateView.address()) + " " + privateView.get(JAVA_BYTE, 5));
        attempt("typed force", typed::force);
        attempt("typed slice load", typed.asSlice(1)::load);
        System.out.println("typed round trip " + MemorySegment.ofBuffer(typed.asByteBuffer()).isMapped());
        int[] packed = {0x12345678, 0x7f61ef04};
        MemorySegment words = MemorySegment.ofArray(packed);
        privateView.asSlice(1, 8).copyFrom(words);
        packed[0] = packed[1] = 0;
        MemorySegment.copy(privateView, 1, words, 0, 8);
        if (packed[0] != 0x12345678 || packed[1] != 0x7f61ef04)
            throw new AssertionError("mapped primitive copy");
        privateView.fill((byte) -1);
        privateView.setString(3, "mapped");
        System.out.println("text " + privateView.getString(3) + " " + privateView.get(JAVA_BYTE, 31));
        var big = JAVA_INT_UNALIGNED.withOrder(ByteOrder.BIG_ENDIAN);
        var little = JAVA_INT_UNALIGNED.withOrder(ByteOrder.LITTLE_ENDIAN);
        int[] values = {0x11223344, -77, 123};
        MemorySegment.copy(values, 0, privateView, big, 1, 3);
        MemorySegment.copy(privateView, big, 1, privateView, little, 4, 3);
        int[] output = new int[3];
        MemorySegment.copy(privateView, little, 4, output, 0, 3);
        System.out.println("swap " + Arrays.toString(output));
        MemorySegment snapshot = MemorySegment.ofArray(privateView.toArray(JAVA_BYTE));
        System.out.println("match " + snapshot.mismatch(privateView));
        privateView.set(JAVA_BYTE, 17, (byte) 0);
        System.out.println("mismatch " + MemorySegment.mismatch(privateView, 2, 32, snapshot, 2, 32));
        MemorySegment emptySlice = shared.asSlice(1, 0);
        arena.close();
        attempt("closed empty slice", emptySlice::load);
        describe("closed", shared);
        attempt("closed typed", () -> typed.get(JAVA_BYTE, 0));
        attempt("closed typed int", () -> ints.get(1));
        attempt("closed get", () -> shared.get(JAVA_BYTE, 0));
        attempt("closed fill", () -> middle.fill((byte) 0));
        attempt("closed mapped buffer", () -> part.get(0));
        attempt("closed round trip", () -> back.get(JAVA_BYTE, 0));
        attempt("closed force", shared::force);
        attempt("closed load", shared::load);
        attempt("closed loaded", shared::isLoaded);
        attempt("closed unload", shared::unload);
        window.set(JAVA_BYTE, 30, (byte) 88);
        window.force();
        System.out.println("independent " + buffer.get(32) + " " + Files.readAllBytes(path)[33]);
    }

    private static void validation(Path path) throws IOException {
        try (Arena arena = Arena.ofShared();
             FileChannel read = FileChannel.open(path, READ);
             FileChannel write = FileChannel.open(path, WRITE);
             FileChannel both = FileChannel.open(path, READ, WRITE)) {
            Arena closed = Arena.ofConfined();
            closed.close();
            attempt("null mode", () -> both.map(null, 0, 1, arena));
            attempt("null arena", () -> both.map(READ_ONLY, 0, 1, null));
            attempt("closed arena", () -> both.map(READ_ONLY, -1, 1, closed));
            attempt("negative position", () -> both.map(READ_ONLY, -1, 1, arena));
            attempt("negative size", () -> both.map(READ_ONLY, 0, -1, arena));
            attempt("overflow", () -> both.map(READ_ONLY, Long.MAX_VALUE, 1, arena));
            attempt("write only", () -> write.map(READ_ONLY, 0, 1, arena));
            attempt("read only shared", () -> read.map(READ_WRITE, 0, 1, arena));
            attempt("read only private", () -> read.map(PRIVATE, 0, 1, arena));
            attempt("read only extend", () -> read.map(READ_ONLY, 48, 1, arena));
            MemorySegment empty = both.map(READ_ONLY, 48, 0, arena);
            describe("empty", empty);
            System.out.println("empty loaded " + empty.isLoaded());
            empty.load();
            empty.unload();
            empty.force();
            Arena temporary = Arena.ofConfined();
            MemorySegment closedEmpty = both.map(READ_ONLY, 0, 0, temporary);
            temporary.close();
            attempt("closed empty load", closedEmpty::load);
            attempt("closed empty force", closedEmpty::force);
            MemorySegment extended = both.map(READ_WRITE, 46, 8, arena);
            System.out.println("extended " + both.size() + " " + extended.get(JAVA_BYTE, 7));
            extended.set(JAVA_BYTE, 7, (byte) 90);
            extended.force();
            both.close();
            attempt("closed channel", () -> both.map(READ_ONLY, 0, 1, arena));
            attempt("closed negative", () -> both.map(READ_ONLY, -1, 1, arena));
        }
    }

    private static final java.util.concurrent.LinkedBlockingQueue<Byte> events =
            new java.util.concurrent.LinkedBlockingQueue<>();

    private static void automatic(Path path) throws IOException {
        try (FileChannel reader = FileChannel.open(path, READ)) {
            Arena arena = Arena.ofAuto();
            MemorySegment segment = reader.map(READ_ONLY, 2, 8, arena);
            // The later registration runs before the mapping is released.
            segment.reinterpret(arena, view -> events.add(view.get(JAVA_BYTE, 3)));
        }
    }

    public static void main(String[] args) throws Exception {
        Path path = Path.of("mapped.bin");
        byte[] initial = new byte[48];
        for (int i = 0; i < initial.length; i++) initial[i] = (byte) i;
        Files.write(path, initial);
        automatic(path);
        Byte result = null;
        for (int i = 0; i < 20 && result == null; i++) {
            System.gc();
            result = events.poll(100, java.util.concurrent.TimeUnit.MILLISECONDS);
        }
        if (result == null || result != 5) throw new AssertionError("automatic mapping");
        System.out.println("automatic " + result);
        sharing(path);
        validation(path);
    }
}
