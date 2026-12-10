import java.io.File;
import java.io.FileDescriptor;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.RandomAccessFile;
import java.nio.ByteBuffer;
import java.nio.channels.FileChannel;
import java.util.Arrays;

public final class FileInputStreamProbe {
    private interface Action {
        Object run() throws Exception;
    }

    private static final class Tracking extends FileInputStream {
        int closes;

        Tracking(FileDescriptor descriptor) {
            super(descriptor);
        }

        @Override public void close() throws IOException {
            closes++;
            super.close();
        }
    }

    private static void attempt(String label, Action action) {
        try {
            System.out.println(label + " " + action.run());
        } catch (Exception error) {
            System.out.println(label + " " + error.getClass().getSimpleName() + " " + error.getMessage());
        }
    }

    private static void named() throws Exception {
        try (FileOutputStream out = new FileOutputStream("data.bin")) {
            out.write(new byte[] {1, 2, 3, 4, 5, 6, 7, 8});
        }
        try (FileInputStream stream = new FileInputStream(new File("data.bin"));
             FileInputStream independent = new FileInputStream("data.bin")) {
            FileDescriptor fd = stream.getFD();
            FileChannel channel = stream.getChannel();
            System.out.println("identity " + (fd == stream.getFD()) + " " + (channel == stream.getChannel())
                    + " " + fd.valid() + " " + (fd != independent.getFD()));
            byte[] bytes = {-1, -1, -1, -1, -1};
            System.out.println("bulk " + stream.read(bytes, 1, 3) + " " + Arrays.toString(bytes)
                    + " " + channel.position() + " " + stream.available());
            ByteBuffer one = ByteBuffer.allocate(1);
            channel.position(5);
            System.out.println("channel read " + channel.read(one) + " " + one.get(0) + " "
                    + channel.position() + " " + stream.read() + " " + independent.read());
            one.clear();
            channel.read(one, 2);
            System.out.println("positioned " + one.get(0) + " " + channel.position());
            attempt("write through read channel", () -> channel.write(ByteBuffer.wrap(new byte[] {9})));
            System.out.println("skip beyond EOF " + stream.skip(17) + " " + channel.position() + " " + stream.available()
                    + " " + stream.read());
            System.out.println("skip backward " + stream.skip(-20) + " " + channel.position());
            attempt("skip before start", () -> stream.skip(-50));
            stream.close();
            System.out.println("closed via stream " + channel.isOpen() + " " + fd.valid() + " " + independent.read());
            attempt("closed bytes", () -> stream.read(new byte[0]));
            attempt("closed available", stream::available);
            attempt("closed skip", () -> stream.skip(0));
        }
    }

    private static void shared() throws Exception {
        RandomAccessFile file = new RandomAccessFile("shared.bin", "rw");
        file.write(new byte[] {11, 12, 13, 14, 15});
        file.seek(0);
        FileDescriptor fd = file.getFD();
        Tracking first = new Tracking(fd);
        Tracking second = new Tracking(fd);
        System.out.println("shared reads " + first.read() + " " + second.read() + " " + file.read()
                + " " + (first.getFD() == second.getFD()) + " " + (second.getFD() == fd));
        FileChannel parent = file.getChannel();
        FileChannel c1 = first.getChannel();
        FileChannel c2 = second.getChannel();
        System.out.println("shared channels " + (c1 != c2) + " " + (c1 != parent)
                + " " + c1.position() + " " + c2.position() + " " + parent.position());
        parent.write(ByteBuffer.wrap(new byte[] {93}), 1);
        c2.position(1);
        System.out.println("shared reposition " + first.read() + " " + c2.position() + " " + file.getFilePointer());
        c1.close();
        System.out.println("closed all " + c1.isOpen() + " " + c2.isOpen() + " " + parent.isOpen()
                + " " + fd.valid() + " " + first.closes + " " + second.closes);
        attempt("closed parent", file::read);
        attempt("closed peer", second::read);
        attempt("closed first skip", () -> second.skip(0));
        attempt("closed peer descriptor", () -> { fd.sync(); return 0; });
    }

    private static void invalid() throws Exception {
        attempt("null name", () -> new FileInputStream((String) null));
        attempt("null file", () -> new FileInputStream((File) null));
        attempt("null fd", () -> new FileInputStream((FileDescriptor) null));
        attempt("missing", () -> new FileInputStream("missing"));
        attempt("directory", () -> new FileInputStream("."));
        attempt("invalid name", () -> new FileInputStream("a\u0000b"));
        try (FileInputStream invalid = new FileInputStream(new FileDescriptor())) {
            attempt("invalid read", invalid::read);
            attempt("invalid available", invalid::available);
            attempt("invalid skip", () -> invalid.skip(0));
            System.out.println("invalid channel open " + invalid.getChannel().isOpen());
            attempt("invalid channel state", () -> invalid.getChannel().position());
        }
        FileInputStream late = new FileInputStream("data.bin");
        late.close();
        System.out.println("late channel " + late.getChannel().isOpen() + " " + late.getFD().valid());
    }

    public static void main(String[] args) throws Exception {
        if (args.length != 0 && args[0].equals("preopen")) {
            try (FileInputStream input = new FileInputStream("escape.bin")) {
                input.read();
                throw new AssertionError("stream opened a file outside its preopen");
            } catch (IOException expected) {
                System.out.println("preopen " + expected.getClass().getSimpleName());
            }
            return;
        }
        named();
        shared();
        invalid();
    }
}
