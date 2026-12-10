import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.io.SequenceInputStream;
import java.lang.reflect.Method;
import java.util.Enumeration;
import java.util.NoSuchElementException;

public final class SequenceInputStreamProbe {
    private static final class Source extends ByteArrayInputStream {
        private final IOException failure;
        int closes;
        int transfers;

        Source(IOException failure, byte... bytes) {
            super(bytes);
            this.failure = failure;
        }

        public void close() throws IOException {
            ++closes;
            if (failure != null) throw failure;
        }

        public long transferTo(OutputStream output) throws IOException {
            ++transfers;
            int count = available();
            int next;
            while ((next = read()) >= 0) output.write(next);
            return count;
        }
    }

    private static final class Sources implements Enumeration<InputStream> {
        private final InputStream[] streams;
        private int index;
        int checks;

        Sources(InputStream... streams) {
            this.streams = streams;
        }

        public boolean hasMoreElements() {
            ++checks;
            return index < streams.length;
        }

        public InputStream nextElement() {
            if (index == streams.length) throw new NoSuchElementException();
            return streams[index++];
        }
    }

    private static final class Derived extends SequenceInputStream {
        Derived(InputStream first, InputStream second) {
            super(first, second);
        }
    }

    public static void main(String[] args) throws Exception {
        Source first = new Source(null, (byte) 1, (byte) 2);
        Source blank = new Source(null);
        Source last = new Source(null, (byte) 3, (byte) 4);
        Sources streams = new Sources(first, blank, last);
        SequenceInputStream input = new SequenceInputStream(streams);
        byte[] bytes = new byte[4];
        System.out.println("initial=" + streams.checks + ":" + input.available());
        System.out.println("first=" + input.read(bytes, 1, 3) + ":" + bytes[1] + ":" + bytes[2]
            + ":" + input.available() + ":" + first.closes + ":" + streams.checks);
        System.out.println("advance=" + input.read() + ":" + first.closes + ":" + blank.closes
            + ":" + streams.checks + ":" + input.available());
        System.out.println("last=" + input.read(bytes, 1, 3) + ":" + bytes[1] + ":" + last.closes);
        System.out.println("eof=" + input.read() + ":" + input.read(null, -1, -1) + ":" + last.closes);
        input.close();
        System.out.println("closed=" + input.available() + ":" + first.closes + ":"
            + blank.closes + ":" + last.closes);

        SequenceInputStream pair = new SequenceInputStream(
            new Source(null, (byte) 10),
            new Source(null, (byte) 20));
        System.out.println("empty-read=" + pair.read(bytes, 4, 0));
        try {
            pair.read(bytes, 1, 10);
        } catch (IndexOutOfBoundsException e) {
            System.out.println("range=" + e.getMessage());
        }
        System.out.println("paired=" + pair.read() + ":" + pair.read() + ":" + pair.read());

        try {
            new SequenceInputStream((Enumeration<InputStream>) null);
        } catch (NullPointerException e) {
            System.out.println("null-enumeration=" + e.getMessage());
        }
        SequenceInputStream lateNull = new SequenceInputStream(
            new Source(null, (byte) 5), null);
        System.out.println("late-null-first=" + lateNull.read());
        try {
            lateNull.read();
        } catch (NullPointerException e) {
            System.out.println("late-null=" + e.getMessage() + ":" + lateNull.available());
        }

        Source broken = new Source(new IOException("one"), (byte) 6);
        Source alsoBroken = new Source(new IOException("two"), (byte) 7);
        SequenceInputStream closes = new SequenceInputStream(broken, alsoBroken);
        try {
            closes.close();
        } catch (IOException e) {
            Throwable[] suppressed = e.getSuppressed();
            System.out.println("close-errors=" + e.getMessage() + ":" + suppressed.length
                + ":" + (suppressed.length == 0 ? "-" : suppressed[0].getMessage()));
        }
        System.out.println("close-progress=" + broken.closes + ":" + alsoBroken.closes + ":" + closes.read());

        Source readBroken = new Source(new IOException("advance"));
        Source unread = new Source(null, (byte) 8);
        SequenceInputStream advancement = new SequenceInputStream(readBroken, unread);
        try {
            advancement.read();
        } catch (IOException e) {
            System.out.println("advance-error=" + e.getMessage() + ":" + readBroken.closes + ":" + unread.closes);
        }

        Method transfer;
        try {
            transfer = InputStream.class.getMethod("transferTo", OutputStream.class);
        } catch (NoSuchMethodException absent) {
            System.out.println("transfer=absent");
            return;
        }
        Source left = new Source(null, (byte) 30);
        Source right = new Source(null, (byte) 31);
        SequenceInputStream joined = new SequenceInputStream(left, right);
        ByteArrayOutputStream output = new ByteArrayOutputStream();
        Object transferred = transfer.invoke(joined, output);
        bytes = output.toByteArray();
        System.out.println("transfer=" + transferred + ":" + bytes[0] + ":" + bytes[1]
            + ":" + left.transfers + ":" + right.transfers + ":" + left.closes + ":" + right.closes);
        Source derivedLeft = new Source(null, (byte) 40);
        Source derivedRight = new Source(null, (byte) 41);
        OutputStream discarded = new ByteArrayOutputStream();
        Object derivedTransfer = transfer.invoke(new Derived(derivedLeft, derivedRight), discarded);
        System.out.println("derived-transfer=" + derivedTransfer + ":" + derivedLeft.transfers
            + ":" + derivedRight.transfers + ":" + derivedLeft.closes + ":" + derivedRight.closes);
    }
}
