import java.io.*;
import java.nio.ByteBuffer;
import java.nio.channels.FileChannel;

public class StandardDescriptorsProbe {
    static void check(boolean ok, String message) {
        if (!ok) throw new AssertionError(message);
    }

    public static void main(String[] args) throws Exception {
        FileDescriptor input = FileDescriptor.in;
        FileDescriptor output = FileDescriptor.out;
        FileDescriptor error = FileDescriptor.err;
        check(input.valid() && output.valid() && error.valid(), "standard descriptors");
        check(!new FileDescriptor().valid(), "unbound descriptor");
        FileInputStream first = new FileInputStream(input);
        FileInputStream second = new FileInputStream(input);
        FileOutputStream sink = new FileOutputStream(output);
        FileOutputStream alias = new FileOutputStream(output);
        FileOutputStream errors = new FileOutputStream(error);
        check(first.getFD() == input && sink.getFD() == output && errors.getFD() == error, "identity");
        if (args.length > 0 && "bulk".equals(args[0])) {
            byte[] block = new byte[20003];
            new DataInputStream(first).readFully(block);
            check(second.read() == -1, "bulk EOF");
            sink.write(block);
            errors.write(block, 127, 18001);
            return;
        }
        check(first.read() == 255, "unsigned byte");
        byte[] buffer = new byte[6];
        check(second.read(buffer, 1, 2) == 2, "read range");
        sink.write(buffer, 1, 2);
        FileChannel reader = first.getChannel();
        ByteBuffer direct = ByteBuffer.allocateDirect(2);
        check(reader.read(direct) == 2, "channel read");
        direct.flip();
        check(alias.getChannel().write(direct) == 2, "channel write");
        check(System.in.read() == 'Z', "shared stdin");
        check(second.read() == -1, "EOF");
        alias.write(255);
        errors.write(new byte[]{0, 1, 2, 3}, 1, 2);
        errors.write(10);
        System.out.println("stdout");
        System.err.println("stderr");
        if (args.length != 0) {
            System.err.close();
            check(!error.valid(), "closed stderr");
            try {
                errors.write(42);
                throw new AssertionError("stderr write succeeded");
            } catch (IOException expected) {
                System.out.println("stderr closed");
            }
            return;
        }
        first.close();
        check(!input.valid() && !reader.isOpen(), "shared close");
        try {
            second.read();
            throw new AssertionError("read succeeded");
        } catch (IOException expected) {
            System.out.println("stdin closed");
        }
        sink.close();
        check(!output.valid() && error.valid(), "independent output descriptors");
        try {
            alias.write(99);
            throw new AssertionError("stdout write succeeded");
        } catch (IOException expected) {
            System.err.println("stdout closed");
        }
        System.out.print("hidden");
        System.err.println(System.out.checkError());
    }
}
