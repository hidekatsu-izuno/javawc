import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStream;
import java.nio.ByteBuffer;
import java.nio.channels.SeekableByteChannel;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.OpenOption;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.nio.file.StandardOpenOption;
import java.util.EnumSet;

public final class FileInputProbe {
    interface Action {
        void run() throws IOException;
    }

    private static void report(String label, Action operation) throws IOException {
        try {
            operation.run();
        } catch (IOException | IllegalArgumentException | UnsupportedOperationException
                 | NullPointerException exception) {
            System.out.println(label + " " + exception.getClass().getSimpleName()
                + " " + exception.getMessage());
        }
    }

    public static void main(String[] args) throws Exception {
        Path bytes = Paths.get("bytes.bin");
        Path text = Paths.get("utf8.txt");
        Path latin = Paths.get("latin.txt");
        Path broken = Paths.get("broken.txt");
        Path scratch = Paths.get("delete.txt");
        try (InputStream input = Files.newInputStream(bytes, StandardOpenOption.READ,
                StandardOpenOption.READ)) {
            byte[] buffer = new byte[4];
            System.out.println("bytes " + input.available() + "/" + (char) input.read()
                + "/" + input.skip(2) + "/" + input.read(buffer, 1, 2)
                + "/" + (char) buffer[1] + (char) buffer[2] + "/" + input.available());
            input.close();
            report("closed", input::read);
        }
        try (SeekableByteChannel channel = Files.newByteChannel(bytes)) {
            channel.position(8);
            ByteBuffer buffer = ByteBuffer.allocate(4);
            System.out.println("channel " + channel.read(buffer) + "/" + channel.position());
        }
        try (SeekableByteChannel channel = Files.newByteChannel(bytes,
                EnumSet.of(StandardOpenOption.READ))) {
            System.out.println("set " + channel.size());
        }
        try (BufferedReader reader = Files.newBufferedReader(text)) {
            String first = reader.readLine();
            String second = reader.readLine();
            System.out.println("UTF-8 " + first.codePointAt(0) + "/" + second.codePointAt(0)
                + "/" + (reader.readLine() == null));
        }
        try (BufferedReader reader = Files.newBufferedReader(latin, StandardCharsets.ISO_8859_1)) {
            System.out.println("Latin-1 " + reader.readLine().codePointAt(0));
        }
        try (BufferedReader reader = Files.newBufferedReader(broken)) {
            report("malformed", reader::read);
        }
        try (InputStream input = Files.newInputStream(scratch, StandardOpenOption.DELETE_ON_CLOSE)) {
            System.out.println("delete on close " + Files.exists(scratch) + "/" + input.read());
        }
        System.out.println("deleted " + Files.exists(scratch));
        report("missing", () -> Files.newInputStream(Paths.get("missing.txt")).close());
        report("append", () -> Files.newInputStream(bytes, StandardOpenOption.APPEND).close());
        report("write", () -> Files.newInputStream(bytes, StandardOpenOption.WRITE).close());
        report("null args", () -> Files.newInputStream(bytes, (OpenOption[]) null).close());
        report("nofollow", () -> Files.newInputStream(Paths.get("link.bin"),
            LinkOption.NOFOLLOW_LINKS).close());
        try (InputStream input = Files.newInputStream(Paths.get("folder"))) {
            report("directory", input::read);
        }
        System.out.println(Files.class.getMethod("newInputStream", Path.class, OpenOption[].class)
            .getExceptionTypes()[0].getName());
    }
}
