import java.io.*;
import java.nio.ByteOrder;
import javax.imageio.stream.*;

public class ImageFileProbe {
    static void bulkWrite(File f) throws IOException {
        try (FileImageOutputStream out = new FileImageOutputStream(f)) {
            byte[] bytes = {11, 22, 33, 44};
            out.write(bytes);
            out.seek(1);
            out.writeBits(5, 3);
            out.write(bytes, 1, 2);
            System.out.println(out.getStreamPosition() + " " + out.getBitOffset());
            out.writeBit(1);
            out.write(bytes, 4, 0);
            System.out.println(out.getStreamPosition() + " " + out.length());
            out.writeBit(1);
            try { out.write(bytes, 3, 2); throw new AssertionError(); }
            catch (IndexOutOfBoundsException expected) {
                System.out.println(out.getStreamPosition() + " " + out.getBitOffset());
            }
            out.writeBit(1);
            try { out.write(null, 0, 1); throw new AssertionError(); }
            catch (NullPointerException expected) {
                System.out.println(out.getStreamPosition() + " " + out.getBitOffset());
            }
            out.seek(0);
            byte[] actual = new byte[7];
            out.readFully(actual);
            System.out.println(java.util.Arrays.toString(actual));
            out.flushBefore(2);
            out.flush();
            System.out.println(out.getFlushedPosition());
        }
    }

    static void bulk(ImageInputStream in) throws IOException {
        byte[] b = new byte[6];
        in.seek(1);
        in.setBitOffset(3);
        System.out.println(in.read(b, 2, 4) + " " + java.util.Arrays.toString(b)
                + " " + in.getStreamPosition() + " " + in.getBitOffset());
        in.setBitOffset(2);
        System.out.println(in.read(b, 6, 0) + " " + in.getBitOffset());
        System.out.println(in.read(b) + " " + in.getStreamPosition());
        in.setBitOffset(5);
        try { in.read(b, 4, 3); throw new AssertionError(); }
        catch (IndexOutOfBoundsException expected) {
            System.out.println(in.getStreamPosition() + " " + in.getBitOffset());
        }
    }

    static void save(ImageOutputStream out) throws IOException {
        try {
            out.writeInt(0x12345678);
            out.seek(1);
            out.writeByte(0);
            out.seek(0);
            System.out.println(out.readInt());
            System.out.println(out.length() + " " + out.isCachedFile());
            if (out instanceof FileImageOutputStream) bulk(out);
        } finally { out.close(); }
    }

    static void load(ImageInputStream in) throws IOException {
        try {
            in.setByteOrder(ByteOrder.LITTLE_ENDIAN);
            System.out.println(in.readInt());
            in.seek(1);
            System.out.println(in.readUnsignedShort());
            System.out.println(in.length() + " " + in.isCachedFile());
            if (in instanceof FileImageInputStream) bulk(in);
        } finally { in.close(); }
    }

    public static void main(String[] args) throws Exception {
        File dir = new File(args.length == 0 ? "." : args[0]);
        File f = File.createTempFile("image", ".bin", dir);
        try {
            save(new FileImageOutputStream(f));
            load(new FileImageInputStream(f));
            bulkWrite(f);
        } finally { f.delete(); }
        ByteArrayOutputStream sink = new ByteArrayOutputStream();
        save(new FileCacheImageOutputStream(sink, dir));
        load(new FileCacheImageInputStream(new ByteArrayInputStream(sink.toByteArray()), dir));
    }
}
