import java.io.BufferedReader;
import java.io.IOException;
import java.io.Reader;
import java.io.StringReader;
import java.io.UncheckedIOException;
import java.util.Iterator;
import java.util.NoSuchElementException;
import java.util.Spliterator;
import java.util.stream.Collectors;
import java.util.stream.Stream;

public final class BufferedReaderProbe {
    private static final class Chunks extends Reader {
        private final String data;
        private final int chunk;
        private final boolean ready;
        private boolean returnZero;
        private int position;
        private int calls;
        private int closes;

        Chunks(String data, int chunk, boolean ready, boolean returnZero) {
            this.data = data;
            this.chunk = chunk;
            this.ready = ready;
            this.returnZero = returnZero;
        }

        @Override
        public int read(char[] chars, int offset, int length) {
            calls++;
            if (returnZero) {
                returnZero = false;
                return 0;
            }
            if (position == data.length()) {
                return -1;
            }
            int count = Math.min(chunk, Math.min(length, data.length() - position));
            for (int i = 0; i < count; i++) {
                chars[offset + i] = data.charAt(position++);
            }
            return count;
        }

        @Override
        public boolean ready() {
            return ready && position < data.length();
        }

        @Override
        public void close() throws IOException {
            closes++;
            throw new IOException("delegate close");
        }
    }

    private static final class CountingLines extends BufferedReader {
        private int calls;

        CountingLines(String text) {
            super(new StringReader(text), 2);
        }

        @Override
        public String readLine() throws IOException {
            calls++;
            return super.readLine();
        }
    }

    private static void errors(BufferedReader input) throws IOException {
        try {
            input.reset();
        } catch (IOException expected) {
            System.out.println(expected.getMessage());
        }
        try {
            input.mark(-1);
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        try {
            input.skip(-1);
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        try {
            input.read(new char[3], 2, 2);
        } catch (IndexOutOfBoundsException expected) {
            System.out.println(expected.getClass().getSimpleName() + ":" + expected.getMessage());
        }
    }

    public static void main(String[] args) throws IOException {
        BufferedReader lines = new BufferedReader(new StringReader("alpha\r\nbeta\ngamma\r\rd\n日😀本"), 2);
        System.out.println(lines.markSupported() + ":" + lines.ready());
        String line;
        while ((line = lines.readLine()) != null) {
            System.out.println("[" + line + "]");
        }
        System.out.println(lines.read() + ":" + lines.skip(5));
        lines.close();
        try {
            lines.ready();
        } catch (IOException expected) {
            System.out.println(expected.getMessage());
        }

        BufferedReader marked = new BufferedReader(new StringReader("xy\r\nz\rnext\nthird"), 2);
        errors(marked);
        System.out.println(marked.readLine());
        marked.mark(11);
        System.out.println(marked.readLine() + ":" + marked.readLine());
        marked.reset();
        System.out.println(marked.readLine() + ":" + marked.ready());
        System.out.println(marked.skip(2) + ":" + (char) marked.read() + ":" + marked.readLine());
        marked.mark(1);
        System.out.println(marked.skip(17));
        try {
            marked.reset();
        } catch (IOException expected) {
            System.out.println(expected.getMessage());
        }
        marked.close();

        Chunks source = new Chunks("abcdefghi", 2, true, true);
        BufferedReader aggregate = new BufferedReader(source, 6);
        char[] output = "5555555555".toCharArray();
        System.out.println(aggregate.read(output, 1, 5) + ":" + new String(output) + ":" + source.calls);
        System.out.println(aggregate.read(output, 0, 8) + ":" + new String(output) + ":" + source.calls);
        System.out.println(aggregate.read(output, 0, 0) + ":" + aggregate.read(output, 0, 1));
        try {
            aggregate.close();
        } catch (IOException expected) {
            System.out.println(expected.getMessage());
        }
        aggregate.close();
        System.out.println(source.closes);

        Chunks deferred = new Chunks("abcdef", 2, false, false);
        BufferedReader blocking = new BufferedReader(deferred, 2);
        System.out.println(blocking.read(output, 0, 6) + ":" + new String(output, 0, 2));
        System.out.println(blocking.read(output, 0, 6) + ":" + new String(output, 0, 2));
        try {
            new BufferedReader(new StringReader("bad"), 0);
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        lazyLines();
    }

    private static void lazyLines() throws IOException {
        CountingLines counted = new CountingLines("one\r\ntwo\n");
        Stream<String> stream = counted.lines();
        System.out.println(counted.calls + ":" + stream.isParallel());
        Iterator<String> iterator = stream.iterator();
        System.out.println(iterator.hasNext() + ":" + iterator.hasNext() + ":" + counted.calls);
        System.out.println(iterator.next() + ":" + iterator.next() + ":" + counted.calls);
        System.out.println(iterator.hasNext() + ":" + counted.calls);
        try {
            iterator.next();
        } catch (NoSuchElementException expected) {
            System.out.println(expected.getClass().getName());
        }
        stream.close();
        System.out.println(counted.readLine() == null);
        counted.close();
        try {
            counted.lines().count();
        } catch (UncheckedIOException expected) {
            System.out.println(expected.getCause().getMessage());
        }
        try (BufferedReader joined = new BufferedReader(new StringReader("a\n\nb\r\nc"))) {
            System.out.println(joined.lines().collect(Collectors.joining("|")));
        }
        try (BufferedReader flags = new BufferedReader(new StringReader("line"))) {
            Spliterator<String> split = flags.lines().spliterator();
            System.out.println(split.characteristics() + ":" + (split.estimateSize() == Long.MAX_VALUE));
        }
    }
}
