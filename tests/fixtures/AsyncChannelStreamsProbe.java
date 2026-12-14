import java.io.*;
import java.nio.ByteBuffer;
import java.nio.channels.*;
import java.util.concurrent.*;

public final class AsyncChannelStreamsProbe implements AsynchronousByteChannel {
    static final class Retry implements Future<Integer> {
        public boolean cancel(boolean interrupt) { return false; }
        public boolean isCancelled() { return false; }
        public boolean isDone() { return false; }
        public Integer get() throws InterruptedException { throw new InterruptedException(); }
        public Integer get(long timeout, TimeUnit unit) throws InterruptedException { return get(); }
    }

    boolean open = true;
    boolean interrupt;
    boolean fail;
    int requests;
    int next;
    final byte[] source = {(byte) 255, 65, 66, 67};
    final ByteArrayOutputStream sink = new ByteArrayOutputStream();

    public boolean isOpen() { return open; }
    public void close() { open = false; }
    public <A> void read(ByteBuffer b, A a, CompletionHandler<Integer,? super A> h) {
        throw new AssertionError();
    }
    public <A> void write(ByteBuffer b, A a, CompletionHandler<Integer,? super A> h) {
        throw new AssertionError();
    }
    Future<Integer> before() {
        requests++;
        if (interrupt) {
            interrupt = false;
            return new Retry();
        }
        if (fail) {
            CompletableFuture<Integer> f = new CompletableFuture<>();
            f.completeExceptionally(new IOException("failed"));
            return f;
        }
        return null;
    }
    public Future<Integer> read(ByteBuffer b) {
        Future<Integer> early = before();
        if (early != null) return early;
        int n = Math.min(Math.min(b.remaining(), 2), source.length - next);
        b.put(source, next, n);
        next += n;
        return CompletableFuture.completedFuture(n == 0 ? -1 : n);
    }
    public Future<Integer> write(ByteBuffer b) {
        Future<Integer> early = before();
        if (early != null) return early;
        int n = Math.min(2, b.remaining());
        for (int i = 0; i < n; ++i) sink.write(b.get());
        return CompletableFuture.completedFuture(n);
    }

    public static void main(String[] args) throws Exception {
        AsyncChannelStreamsProbe channel = new AsyncChannelStreamsProbe();
        InputStream in = Channels.newInputStream(channel);
        byte[] bytes = new byte[7];
        System.out.println(in.available() + ":" + in.read(bytes, 7, 0) + ":" + channel.requests);
        channel.interrupt = true;
        System.out.println(in.read() + ":" + Thread.interrupted() + ":" + channel.requests);
        System.out.println(in.read(bytes, 2, 4) + ":" + bytes[2] + ":" + bytes[3]);
        System.out.println(in.read() + ":" + in.read());
        channel.fail = true;
        channel.interrupt = true;
        try { in.read(); }
        catch (IOException e) {
            System.out.println(e.getMessage() + ":" + e.getCause().getMessage() + ":" + Thread.interrupted());
        }
        in.close();
        System.out.println(channel.isOpen());

        channel = new AsyncChannelStreamsProbe();
        OutputStream out = Channels.newOutputStream(channel);
        out.write(bytes, 7, 0);
        channel.interrupt = true;
        out.write(new byte[] {0, 66, 67, 68, 69, 70, 0}, 1, 5);
        out.write(71);
        System.out.println(channel.sink.toString("US-ASCII") + ":" + Thread.interrupted() + ":" + channel.requests);
        channel.fail = true;
        try { out.write(1); }
        catch (IOException e) { System.out.println(e.getCause().getMessage()); }
        try { out.write(bytes, 5, 3); }
        catch (IndexOutOfBoundsException e) { System.out.println("bounds"); }
        out.close();
        System.out.println(channel.isOpen());
        try { Channels.newOutputStream((AsynchronousByteChannel) null); }
        catch (NullPointerException e) { System.out.println(e.getMessage()); }
    }
}
