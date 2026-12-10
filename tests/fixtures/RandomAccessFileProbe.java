import java.io.Closeable;
import java.io.DataInput;
import java.io.DataOutput;
import java.io.File;
import java.io.FileDescriptor;
import java.io.IOException;
import java.io.RandomAccessFile;
import java.nio.ByteBuffer;
import java.nio.channels.FileChannel;
import java.util.Arrays;

public final class RandomAccessFileProbe {
    private interface Action {
        Object run() throws Exception;
    }

    private static void attempt(String label, Action action) {
        try {
            System.out.println(label + " " + action.run());
        } catch (Exception error) {
            System.out.println(label + " " + error.getClass().getSimpleName() + " " + error.getMessage());
        }
    }

    private static void typed(RandomAccessFile file) throws Exception {
        DataOutput output = file;
        output.writeBoolean(true);
        output.writeByte(-4);
        output.writeShort(0xFE98);
        output.writeChar('字');
        output.writeInt(0x12345678);
        output.writeLong(0x0123456789ABCDEFL);
        output.writeFloat(-12.5F);
        output.writeDouble(60.25);
        output.writeUTF("A\u0000𐐷東京");
        output.writeBytes("az\u0101\rnext\r\n\nend");
        output.writeChars("Ω😺");
        FileChannel channel = file.getChannel();
        System.out.println("typed size " + channel.size() + " " + file.length() + " "
                + channel.position() + " " + (file.getChannel() == channel));
        channel.position(0);
        DataInput input = file;
        System.out.println("typed values " + input.readBoolean() + " " + input.readByte() + " "
                + input.readUnsignedShort() + " " + input.readChar() + " " + input.readInt() + " "
                + input.readLong() + " " + input.readFloat() + " " + input.readDouble() + " "
                + input.readUTF().equals("A\u0000𐐷東京") + " " + file.getFilePointer());
        System.out.println("line one " + input.readLine().equals("az\u0001") + " " + channel.position());
        System.out.println("line two " + input.readLine() + " " + channel.position());
        System.out.println("empty line " + input.readLine().length() + " " + channel.position());
        System.out.println("next bytes " + (char) file.read() + (char) file.read() + (char) file.read());
        System.out.println("char bytes " + (int) input.readChar() + " " + (int) input.readChar() + " " + (int) input.readChar());
        System.out.println("end " + (input.readLine() == null) + " " + file.read());
        attempt("typed EOF", file::readUnsignedByte);
    }

    private static void sharing() throws Exception {
        RandomAccessFile file = new RandomAccessFile(new File("data.bin"), "rw");
        FileDescriptor descriptor = file.getFD();
        System.out.println("fd " + (file.getFD() == descriptor) + " " + descriptor.valid() + " "
                + new FileDescriptor().valid() + " " + (file instanceof Closeable));
        try (RandomAccessFile other = new RandomAccessFile("data.bin", "r")) {
            typed(file);
            System.out.println("independent " + other.getFilePointer() + " " + other.read() + " "
                    + file.getFilePointer() + " " + other.length());
            FileChannel channel = file.getChannel();
            file.seek(0);
            channel.write(ByteBuffer.wrap(new byte[] {11, 12, 13}), 1);
            System.out.println("positioned keeps cursor " + file.getFilePointer());
            channel.write(ByteBuffer.wrap(new byte[] {44, 55}));
            System.out.println("shared write " + file.getFilePointer() + " " + file.read());
            file.seek(256);
            file.setLength(128);
            System.out.println("length and clamp " + file.length() + " " + file.getFilePointer() + " " + channel.position());
            file.seek(140);
            file.setLength(128);
            System.out.println("same length clamp " + file.getFilePointer());
            file.seek(256);
            System.out.println("skip past EOF " + file.skipBytes(4) + " " + file.getFilePointer());
            file.seek(64);
            channel.truncate(12);
            System.out.println("channel truncate " + file.length() + " " + file.getFilePointer());
            file.seek(0);
            byte[] shortRead = new byte[6];
            file.readFully(shortRead, 2, 3);
            System.out.println("read into offset " + Arrays.toString(shortRead) + " " + file.getFilePointer());
            Thread.currentThread().interrupt();
            System.out.println("plain file ignores interrupt " + file.read() + " " + Thread.interrupted());
            descriptor.sync();
            channel.close();
            System.out.println("channel closed both " + (file.getChannel() == channel) + " "
                    + channel.isOpen() + " " + descriptor.valid() + " " + other.getFD().valid());
            attempt("closed file read", file::read);
            attempt("closed descriptor sync", () -> { descriptor.sync(); return 0; });
            file.close();
        }
    }

    private static final class Counting extends RandomAccessFile {
        int byteReads;
        int bulkReads;
        int byteWrites;
        int bulkWrites;
        int closes;

        Counting() throws IOException {
            super("subclass.bin", "rw");
        }

        @Override public int read() throws IOException { byteReads++; return super.read(); }
        @Override public int read(byte[] bytes, int offset, int length) throws IOException {
            bulkReads++;
            return super.read(bytes, offset, length);
        }
        @Override public void write(int value) throws IOException { byteWrites++; super.write(value); }
        @Override public void write(byte[] bytes, int offset, int length) throws IOException {
            bulkWrites++;
            super.write(bytes, offset, length);
        }
        @Override public void close() throws IOException { closes++; super.close(); }
    }

    private static void dispatch() throws IOException {
        Counting subclass = new Counting();
        subclass.writeShort(5);
        subclass.writeInt(7);
        subclass.writeLong(8);
        subclass.writeUTF("line\rnext");
        System.out.println("subclass writes " + subclass.byteWrites + " " + subclass.bulkWrites);
        subclass.seek(0);
        subclass.readShort();
        subclass.readInt();
        subclass.readLong();
        subclass.readUTF();
        subclass.seek(16);
        subclass.readLine();
        System.out.println("subclass reads " + subclass.byteReads + " " + subclass.bulkReads
                + " " + subclass.getFilePointer());
        subclass.getChannel().close();
        System.out.println("subclass closes " + subclass.closes);
    }

    private static void modes() throws Exception {
        for (String mode : new String[] {"rws", "rwd"}) {
            try (RandomAccessFile file = new RandomAccessFile(mode + ".bin", mode)) {
                byte[] data = new byte[140_000];
                data[0] = 2;
                data[data.length - 1] = 99;
                file.write(data);
                file.getFD().sync();
                System.out.println(mode + " written " + file.getFilePointer() + " " + file.length());
                file.seek(0);
                file.readFully(data);
                System.out.println(mode + " read " + data[0] + " " + data[data.length - 1]);
                file.setLength(2);
            }
        }
        try (RandomAccessFile file = new RandomAccessFile("rws.bin", "r")) {
            attempt("readonly write", () -> { file.write(7); return 0; });
            attempt("readonly empty write", () -> { file.write(new byte[0]); return 0; });
            attempt("readonly length", () -> { file.setLength(1); return 0; });
            attempt("negative length", () -> { file.setLength(-1); return 0; });
            attempt("negative seek", () -> { file.seek(-1); return 0; });
            attempt("fully empty null", () -> { file.readFully(null, 0, 0); return 0; });
            attempt("fully negative", () -> { file.readFully(new byte[1], 0, -1); return 0; });
            file.getFD().sync();
        }
        attempt("illegal mode", () -> new RandomAccessFile((String) null, "x"));
        attempt("null mode", () -> new RandomAccessFile("none", null));
        attempt("missing", () -> new RandomAccessFile("none", "r"));
        attempt("directory", () -> new RandomAccessFile(".", "r"));
        attempt("invalid path", () -> new RandomAccessFile("a\u0000b", "r"));
        RandomAccessFile late = new RandomAccessFile("rws.bin", "r");
        late.close();
        System.out.println("channel opened after close " + late.getChannel().isOpen() + " " + late.getFD().valid());
        System.out.println("closed empty read " + late.read(new byte[0]));
        late.write(new byte[0]);
        attempt("closed negative setLength", () -> { late.setLength(-1); return 0; });
    }

    public static void main(String[] args) throws Exception {
        if (args.length != 0 && args[0].equals("preopen")) {
            try (RandomAccessFile file = new RandomAccessFile("escape.bin", "rw")) {
                file.write(99);
                throw new AssertionError("random access escaped its preopen");
            } catch (IOException expected) {
                System.out.println("preopen " + expected.getClass().getSimpleName());
            }
            return;
        }
        sharing();
        modes();
        dispatch();
    }
}
