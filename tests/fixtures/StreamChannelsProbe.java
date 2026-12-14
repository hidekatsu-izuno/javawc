import java.io.*;
import java.nio.*;
import java.nio.channels.*;

public final class StreamChannelsProbe {
    static final class Partial extends InputStream {
        int left = 5;
        int closed;
        boolean interrupt;
        public int read() { return left == 0 ? -1 : left--; }
        public int read(byte[] bytes, int offset, int length) {
            if (interrupt) Thread.currentThread().interrupt();
            if (left == 0) return -1;
            int size = Math.min(2, Math.min(left, length));
            for (int i = 0; i < size; i++) bytes[offset + i] = (byte) read();
            return size;
        }
        public void close() { closed++; }
    }

    static final class Sink extends OutputStream {
        int count;
        int closed;
        boolean interrupt;
        public void write(int b) { throw new AssertionError(); }
        public void write(byte[] bytes, int start, int length) {
            if (interrupt) Thread.currentThread().interrupt();
            count += length;
            System.out.println(length + ":" + bytes[start] + ":" + bytes[start + length - 1]);
        }
        public void close() { closed++; }
    }

    static void interruption(boolean duringCall) throws IOException {
        Partial source = new Partial();
        source.interrupt = duringCall;
        ReadableByteChannel in = Channels.newChannel(source);
        ByteBuffer b = ByteBuffer.allocate(2);
        if (!duringCall) Thread.currentThread().interrupt();
        try { System.out.println(in.read(b)); }
        catch (ClosedByInterruptException expected) { System.out.println("read interrupted"); }
        System.out.println(source.left + ":" + b.position() + ":" + Thread.interrupted()
            + ":" + source.closed + ":" + in.isOpen());

        Sink sink = new Sink();
        sink.interrupt = duringCall;
        WritableByteChannel out = Channels.newChannel(sink);
        b.clear();
        if (!duringCall) Thread.currentThread().interrupt();
        try { System.out.println(out.write(b)); }
        catch (ClosedByInterruptException expected) { System.out.println("write interrupted"); }
        System.out.println(sink.count + ":" + b.position() + ":" + Thread.interrupted()
            + ":" + sink.closed + ":" + out.isOpen());
    }

    public static void main(String[] args) throws Exception {
        interruption(false);
        interruption(true);
        byte[] bytes = new byte[9000];
        bytes[0] = 1;
        bytes[8191] = 2;
        bytes[8192] = 3;
        bytes[8999] = 4;
        ByteBuffer buffer = ByteBuffer.allocateDirect(10000);
        buffer.position(10);
        ReadableByteChannel in = Channels.newChannel(new ByteArrayInputStream(bytes));
        System.out.println(in.read(buffer) + ":" + buffer.position() + ":" + in.read(buffer));
        buffer.flip();
        buffer.position(10);
        ByteBuffer view = buffer.asReadOnlyBuffer();
        Sink sink = new Sink();
        WritableByteChannel out = Channels.newChannel(sink);
        System.out.println(out.write(view) + ":" + view.position() + ":" + out.write(view));
        out.close();
        out.close();
        System.out.println(sink.count + ":" + sink.closed + ":" + out.isOpen());
        view.position(10);
        try { out.write(view); }
        catch (ClosedChannelException expected) { System.out.println("closed output"); }

        System.out.println(view.position() + ":" + sink.count);

        Partial partial = new Partial();
        in = Channels.newChannel(partial);
        buffer = ByteBuffer.allocate(8);
        System.out.println(in.read(buffer) + ":" + in.read(buffer) + ":" + in.read(buffer));
        System.out.println(in.read(buffer) + ":" + buffer.get(4));
        in.close();
        in.close();
        System.out.println(partial.closed + ":" + in.isOpen());
        try { in.read(buffer); }
        catch (ClosedChannelException expected) { System.out.println("closed input"); }

        ByteArrayOutputStream storage = new ByteArrayOutputStream();
        try (OutputStream bridged = Channels.newOutputStream(Channels.newChannel(storage))) {
            bridged.write(bytes, 8191, 2);
        }
        try (InputStream bridged = Channels.newInputStream(
                Channels.newChannel(new ByteArrayInputStream(storage.toByteArray())))) {
            System.out.println(bridged.read() + ":" + bridged.read() + ":" + bridged.read());
        }

        ByteArrayInputStream source = new ByteArrayInputStream(bytes);
        in = Channels.newChannel(source);
        try { in.read(buffer.asReadOnlyBuffer()); }
        catch (IllegalArgumentException expected) { System.out.println("argument"); }
        catch (ReadOnlyBufferException expected) { System.out.println("readonly"); }
        System.out.println(source.available());
        try { Channels.newChannel((InputStream) null); }
        catch (NullPointerException expected) { System.out.println(expected.getMessage()); }
        try { Channels.newChannel((OutputStream) null); }
        catch (NullPointerException expected) { System.out.println(expected.getMessage()); }

        try (FileOutputStream file = new FileOutputStream("views")) {
            out = Channels.newChannel(file);
            System.out.println(file.getChannel() == out);
            out.write(ByteBuffer.wrap(bytes));
        }
        try (FileInputStream file = new FileInputStream("views")) {
            in = Channels.newChannel(file);
            System.out.println(file.getChannel() == in);
            System.out.println(in.read(ByteBuffer.allocate(11)) + ":" + file.getChannel().position());
        }
    }
}
