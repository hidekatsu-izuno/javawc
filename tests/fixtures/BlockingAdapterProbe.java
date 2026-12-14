import java.io.*;
import java.nio.ByteBuffer;
import java.nio.channels.*;
import java.nio.file.*;
import java.nio.file.spi.FileSystemProvider;

public class BlockingAdapterProbe {
    static final Object lock = new Object();
    static volatile boolean ready;
    static int closes;
    static void block() throws IOException {
        synchronized (lock) {
            ready = true;
            try {
                while (true) lock.wait();
            } catch (InterruptedException expected) {
                throw new InterruptedIOException();
            }
        }
    }

    static class Input extends InputStream {
        public int read() throws IOException { block(); return -1; }
        public void close() { closes++; }
    }
    static class Output extends OutputStream {
        public void write(int b) throws IOException { block(); }
        public void close() { closes++; }
    }
    static class Provider extends FileSystemsProbe.ExtraProvider {
        public InputStream newInputStream(Path path, OpenOption... options) {
            return Channels.newInputStream(Channels.newChannel(new Input()));
        }
        public OutputStream newOutputStream(Path path, OpenOption... options) {
            return Channels.newOutputStream(Channels.newChannel(new Output()));
        }
    }
    static class FS extends FilesLinesCloseProbe.Source {
        public FileSystemProvider provider() { return new Provider(); }
    }
    static class Item extends FilesLinesCloseProbe.Item {
        public FileSystem getFileSystem() { return new FS(); }
    }
    static void exercise(int mode) throws Exception {
        ready = false;
        closes = 0;
        Thread worker = new Thread(() -> {
            try {
                ByteBuffer buffer = ByteBuffer.allocate(1);
                switch (mode) {
                case 0: Channels.newChannel(new Input()).read(buffer); break;
                case 1: Channels.newChannel(new Output()).write(buffer); break;
                case 2: Files.newInputStream(new Item()).read(); break;
                case 3: Files.newOutputStream(new Item()).write(42); break;
                }
                throw new AssertionError();
            } catch (IOException e) {
                System.out.println(mode + " " + e.getClass().getSimpleName() + " " + Thread.interrupted());
            }
        });
        worker.start();
        while (!ready) Thread.yield();
        synchronized (lock) {
            worker.interrupt();
            System.out.println("closed at interrupt " + closes);
        }
        worker.join();
        System.out.println("closed after join " + closes);
    }
    public static void main(String[] args) throws Exception {
        for (int i = 0; i < 4; i++) exercise(i);
    }
}
