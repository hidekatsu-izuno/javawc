import java.nio.*;
import java.nio.channels.FileChannel;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.Arrays;

import static java.nio.channels.FileChannel.MapMode.*;
import static java.nio.file.StandardOpenOption.*;

public final class MappedNumericViewsProbe {
    static void report(IntBuffer values) {
        int[] array = new int[values.remaining()];
        values.duplicate().get(array);
        System.out.println(values.position() + ":" + Arrays.toString(array));
    }

    public static void main(String[] args) throws Exception {
        Path file = Paths.get("views");
        Files.write(file, new byte[8192]);
        MappedByteBuffer bytes;
        MappedByteBuffer mirror;
        MappedByteBuffer privateBytes;
        IntBuffer ints;
        try (FileChannel channel = FileChannel.open(file, READ, WRITE)) {
            bytes = channel.map(READ_WRITE, 4089, 128);
            mirror = channel.map(READ_ONLY, 4090, 96);
            privateBytes = channel.map(PRIVATE, 4090, 96);
            bytes.position(1);
            bytes.order(ByteOrder.LITTLE_ENDIAN);
            ints = bytes.asIntBuffer();
            System.out.println(ints.isDirect() + ":" + ints.hasArray() + ":" + ints.capacity());
            System.out.println(channel.map(READ_ONLY, 0, 0).asDoubleBuffer().capacity());
            ints.put(new int[] {1, -2, 3, -4, 5, 6});
        }

        // Each view retains its original order after changing the source.
        bytes.order(ByteOrder.BIG_ENDIAN);
        System.out.println(ints.order() + ":" + bytes.getInt(1) + ":" + ints.get(1));
        System.out.println(bytes.position() + ":" + ints.position());
        ints.flip();
        IntBuffer readOnly = mirror.order(ByteOrder.LITTLE_ENDIAN).asIntBuffer();
        System.out.println(readOnly.isReadOnly() + ":" + readOnly.get(1));
        try { readOnly.put(0, 77); }
        catch (ReadOnlyBufferException expected) { System.out.println("read only"); }
        IntBuffer privateView = privateBytes.order(ByteOrder.LITTLE_ENDIAN).asIntBuffer();
        privateView.put(0, 42);
        ints.put(0, 13);
        System.out.println(privateView.get(0) + ":" + readOnly.get(0));
        ints.position(1);
        IntBuffer slice = ints.slice();
        slice.put(0, 55);
        System.out.println(readOnly.get(1));
        report(ints);
        slice.compact();
        ints.compact();
        ints.flip();
        report(ints);

        IntBuffer from = ints.duplicate();
        from.limit(4);
        IntBuffer to = ints.duplicate();
        to.position(1);
        to.put(from);
        report(ints);
        IntBuffer direct = ByteBuffer.allocateDirect(20).order(ByteOrder.LITTLE_ENDIAN).asIntBuffer();
        direct.put(ints.duplicate());
        direct.flip();
        System.out.println(direct.equals(ints));
        direct.put(2, 404);
        ints.duplicate().put(direct);
        report(ints);
        IntBuffer big = ByteBuffer.allocate(20).asIntBuffer();
        big.put(ints.duplicate());
        big.flip();
        report(big);

        bytes.position(32);
        ShortBuffer shorts = bytes.asShortBuffer();
        shorts.put(new short[] {Short.MIN_VALUE, 13, -7}).flip();
        short[] copy = new short[3];
        shorts.get(copy);
        System.out.println(Arrays.toString(copy));
        bytes.position(40);
        LongBuffer longs = bytes.asLongBuffer();
        longs.put(0, Long.MIN_VALUE + 99);
        System.out.println(bytes.getLong(40) + ":" + longs.get());
        bytes.position(48);
        FloatBuffer floats = bytes.asFloatBuffer();
        floats.put(new float[] {-0.0f, Float.NaN, 0.5f});
        System.out.println(Float.floatToRawIntBits(floats.get(0)) + ":" + Float.isNaN(floats.get(1)));
        bytes.position(64);
        DoubleBuffer doubles = bytes.order(ByteOrder.LITTLE_ENDIAN).asDoubleBuffer();
        doubles.put(0, 1.25).put(1, -2.0);
        System.out.println((bytes.getDouble(64) == 1.25) + ":" + (doubles.get(1) == -2.0));
        bytes.force();
        ByteBuffer disk = ByteBuffer.wrap(Files.readAllBytes(file)).order(ByteOrder.LITTLE_ENDIAN);
        System.out.println(disk.getInt(4090) + ":" + disk.getInt(4098) + ":" + (disk.getDouble(4153) == 1.25));
    }
}
