import java.nio.*;
import java.nio.channels.FileChannel;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;

import static java.nio.channels.FileChannel.MapMode.*;
import static java.nio.file.StandardOpenOption.*;

public final class ByteCharViewsProbe {
    static void probe(ByteBuffer bytes, ByteOrder order) throws Exception {
        bytes.position(1);
        bytes.limit(24);
        CharBuffer chars = bytes.order(order).asCharBuffer();
        System.out.println(chars.isDirect() + ":" + chars.hasArray() + ":" + chars.capacity());
        try { chars.array(); }
        catch (UnsupportedOperationException expected) { System.out.println("no array"); }

        chars.put("xABCy", 1, 4).append('D').put(new char[] {'E', 'F'});
        chars.flip();
        System.out.println(bytes.position() + ":" + (int) bytes.getChar(1));
        bytes.putChar(3, 'z');
        bytes.order(order == ByteOrder.BIG_ENDIAN ? ByteOrder.LITTLE_ENDIAN : ByteOrder.BIG_ENDIAN);
        chars.put(2, '\ufffe');
        System.out.println(chars.order() + ":" + (int) chars.get(2) + ":" + (int) bytes.getChar(5));
        chars.put(2, 'C');
        chars.position(1);
        CharBuffer part = chars.slice();
        part.put(1, 'c');
        System.out.println(part.order() + ":" + part.toString() + ":" + chars.charAt(1));
        CharBuffer subset = chars.subSequence(1, 4);
        System.out.println(subset.toString() + ":" + subset.position() + ":" + subset.capacity());
        CharBuffer ro = chars.asReadOnlyBuffer();
        try { ro.put('X'); }
        catch (ReadOnlyBufferException expected) { System.out.println("read only"); }
        char[] array = new char[5];
        ro.get(array, 1, 3);
        System.out.println(new String(array, 1, 3) + ":" + ro.get());
        CharBuffer dest = CharBuffer.allocate(10);
        dest.put(chars.duplicate());
        dest.flip();
        System.out.println(dest.equals(chars) + ":" + (dest.hashCode() == chars.hashCode()));
        chars.compact();
        chars.put(CharBuffer.wrap("12"));
        System.out.println(CharBuffer.wrap("3456").read(chars));
        chars.flip();
        System.out.println(chars.toString());
    }

    public static void main(String[] args) throws Exception {
        probe(ByteBuffer.allocate(30), ByteOrder.BIG_ENDIAN);
        probe(ByteBuffer.allocateDirect(30), ByteOrder.LITTLE_ENDIAN);
        Path file = Paths.get("views");
        Files.write(file, new byte[8192]);
        MappedByteBuffer bytes;
        CharBuffer mirror;
        try (FileChannel channel = FileChannel.open(file, READ, WRITE)) {
            bytes = channel.map(READ_WRITE, 4090, 30);
            mirror = channel.map(READ_ONLY, 4091, 22).asCharBuffer();
        }
        probe(bytes, ByteOrder.BIG_ENDIAN);
        bytes.force();
        System.out.println(mirror.isReadOnly() + ":" + mirror.toString());
    }
}
