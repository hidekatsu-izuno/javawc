import java.io.File;
import java.io.FileDescriptor;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.FileWriter;
import java.io.IOException;
import java.io.RandomAccessFile;
import java.lang.reflect.Constructor;
import java.nio.ByteBuffer;
import java.nio.channels.FileChannel;
import java.nio.charset.Charset;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Paths;
import java.util.Arrays;

public final class FileWriterProbe {
    private interface Action {
        void run() throws Exception;
    }

    private static void fails(String label, Action action) {
        try {
            action.run();
            System.out.println(label + "=ok");
        } catch (Exception error) {
            System.out.println(label + "=" + error.getClass().getSimpleName() + "|" + error.getMessage());
        }
    }

    private static void print(String name) throws IOException {
        byte[] bytes = Files.readAllBytes(Paths.get(name));
        System.out.println(name + "=" + Arrays.toString(bytes));
    }

    private static void ordinary() throws Exception {
        File file = new File("letters");
        try (FileWriter writer = new FileWriter("letters")) {
            System.out.println("encoding=" + writer.getEncoding());
            writer.write(new char[] { 'x', 'h', '\u00e9', 'x' }, 1, 2);
        }
        FileWriter append = new FileWriter(file, true);
        append.write('\ud83d');
        append.write('\ude80');
        append.close();
        System.out.println("afterClose=" + append.getEncoding());
        fails("closedWriter", () -> append.write('x'));
        print("letters");
        try (FileWriter overwrite = new FileWriter(file)) {
            overwrite.append("short");
        }
        print("letters");
        fails("badPath", () -> new FileWriter("a\u0000b"));
        fails("missingParent", () -> new FileWriter("absent/child"));
        fails("nullName", () -> new FileWriter((String) null));
        fails("nullFile", () -> new FileWriter((File) null));
        fails("nullDescriptor", () -> new FileWriter((FileDescriptor) null));
        fails("invalidDescriptor", () -> writeDescriptor(new FileDescriptor()));
    }

    private static void writeDescriptor(FileDescriptor descriptor) throws IOException {
        try (FileWriter writer = new FileWriter(descriptor)) {
            writer.write('x');
            writer.flush();
        }
    }

    private static void shared() throws Exception {
        RandomAccessFile original = new RandomAccessFile("shared", "rw");
        original.write(new byte[] { 1, 2, 3, 4, 5 });
        original.seek(1);
        FileDescriptor fd = original.getFD();
        FileWriter writer = new FileWriter(fd);
        writer.write("BC");
        writer.flush();
        System.out.println("sharedPosition=" + original.getFilePointer() + "|" + fd.valid());
        original.write(9);
        writer.close();
        fails("closedOwner", () -> original.read());
        print("shared");

        try (FileOutputStream byteStream = new FileOutputStream("bytes")) {
            FileChannel channel = byteStream.getChannel();
            FileDescriptor descriptor = byteStream.getFD();
            byteStream.write(new byte[] { 21, 22, 23 });
            System.out.println("channel=" + (channel == byteStream.getChannel()) + "|"
                    + (descriptor == byteStream.getFD()) + "|" + channel.position());
            channel.position(1);
            byteStream.write(42);
            channel.write(ByteBuffer.wrap(new byte[] { 43 }), 0);
            System.out.println("channelPosition=" + channel.position());
            channel.close();
            System.out.println("channelClose=" + descriptor.valid() + "|" + channel.isOpen());
            fails("closedByteStream", () -> byteStream.write(7));
        }
        print("bytes");

        try (FileInputStream readOnly = new FileInputStream("bytes")) {
            fails("readOnlyDescriptor", () -> writeDescriptor(readOnly.getFD()));
        }
    }

    private static void charsets() throws Exception {
        try {
            Constructor<FileWriter> named = FileWriter.class.getConstructor(String.class, Charset.class);
            Constructor<FileWriter> append = FileWriter.class.getConstructor(File.class, Charset.class, boolean.class);
            try (FileWriter writer = named.newInstance("latin", StandardCharsets.ISO_8859_1)) {
                System.out.println("latinEncoding=" + writer.getEncoding());
                writer.write("caf\u00e9");
            }
            try (FileWriter writer = append.newInstance(new File("latin"), StandardCharsets.ISO_8859_1, true)) {
                writer.write("\u00a1");
            }
            print("latin");
            System.out.println("declaredThrows=" + Arrays.toString(append.getExceptionTypes()));
        } catch (NoSuchMethodException unsupported) {
            System.out.println("charsetConstructors=absent");
        }
        System.out.println("fileConstructorThrows=" + Arrays.toString(
                FileWriter.class.getConstructor(File.class).getExceptionTypes()));
        System.out.println("descriptorConstructorThrows=" + Arrays.toString(
                FileWriter.class.getConstructor(FileDescriptor.class).getExceptionTypes()));
    }

    public static void main(String[] args) throws Exception {
        ordinary();
        shared();
        charsets();
    }
}
