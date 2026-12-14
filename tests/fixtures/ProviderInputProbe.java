import java.io.*;
import java.nio.ByteBuffer;
import java.nio.channels.*;
import java.nio.file.*;
import java.nio.file.attribute.FileAttribute;
import java.nio.file.spi.FileSystemProvider;
import java.util.Set;

public class ProviderInputProbe {
    interface Action { int run() throws Exception; }
    static void interrupted(String label, Action action) throws Exception {
        Thread.currentThread().interrupt();
        try {
            System.out.print(label + " " + action.run());
        } catch (IOException ex) {
            System.out.print(label + " " + ex.getClass().getSimpleName());
        }
        System.out.println(" " + Thread.interrupted());
    }
    static final class Source implements SeekableByteChannel {
        byte[] bytes = {65, 66, 67, 10, 68};
        long advertised;
        int index, closes;
        public int read(ByteBuffer b) {
            if (index == bytes.length) return -1;
            int n = Math.min(Math.min(2, b.remaining()), bytes.length - index);
            b.put(bytes, index, n);
            index += n;
            return n;
        }
        public long size() { return advertised; }
        public long position() { return index; }
        public SeekableByteChannel position(long p) { index = (int)p; return this; }
        public int write(ByteBuffer b) { throw new AssertionError(); }
        public SeekableByteChannel truncate(long n) { throw new AssertionError(); }
        public boolean isOpen() { return closes == 0; }
        public void close() { closes++; }
    }
    static class Provider extends FileSystemsProbe.ExtraProvider {
        Source channel;
        long size;
        public SeekableByteChannel newByteChannel(Path file, Set<? extends OpenOption> options,
                FileAttribute<?>... attrs) {
            System.out.println("open " + attrs.length + "/" + options.size());
            channel = new Source();
            channel.advertised = size;
            return channel;
        }
    }
    static class CustomFS extends FilesLinesCloseProbe.Source {
        Provider storage = new Provider();
        public FileSystemProvider provider() { return storage; }
    }
    static class Item extends FilesLinesCloseProbe.Item {
        final CustomFS fs = new CustomFS();
        public FileSystem getFileSystem() { return fs; }
    }
    public static void main(String[] args) throws Exception {
        Path file = Files.write(Paths.get("file"), new byte[]{65, 66, 67});
        interrupted("input", () -> {
            try (InputStream in = Files.newInputStream(file)) { return in.read(); }
        });
        interrupted("readAll", () -> Files.readAllBytes(file).length);
        interrupted("buffered", () -> {
            try (BufferedReader in = Files.newBufferedReader(file)) { return in.read(); }
        });
        interrupted("lines", () -> Files.readAllLines(file).size());
        interrupted("channel", () -> {
            try (InputStream in = Channels.newInputStream(Files.newByteChannel(file))) { return in.read(); }
        });
        interrupted("output", () -> {
            try (OutputStream out = Files.newOutputStream(file)) { out.write(65); return 1; }
        });
        Item item = new Item();
        Provider provider = item.fs.storage;
        for (long size : new long[]{0, 3, 5, 7}) {
            provider.size = size;
            byte[] bytes = Files.readAllBytes(item);
            System.out.println(bytes.length + "/" + bytes[4] + "/" + provider.channel.closes);
        }
        try (InputStream in = Files.newInputStream(item, StandardOpenOption.READ)) {
            System.out.println(in.read());
        }
        System.out.println(provider.channel.closes);
        try (BufferedReader in = Files.newBufferedReader(item)) {
            System.out.println(in.readLine() + "/" + in.readLine());
        }
        System.out.println(provider.channel.closes);
        interrupted("custom", () -> Files.readAllBytes(item).length);
    }
}
