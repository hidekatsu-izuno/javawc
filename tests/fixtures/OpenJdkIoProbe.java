import java.io.*;
import java.nio.file.*;
import java.time.*;
import java.time.format.*;
import java.util.zip.*;

public class OpenJdkIoProbe {
    static int failures;

    static void check(int id, boolean success) {
        if (!success) failures++;
        System.out.println("JDK-" + id + (success ? " PASS" : " FAIL"));
    }

    interface Action { void run() throws IOException; }

    static boolean fails(Action action) {
        try {
            action.run();
        } catch (IOException expected) {
            return true;
        } catch (RuntimeException unexpected) {
            System.out.println(unexpected.getClass().getName());
        }
        return false;
    }

    static class Broken extends OutputStream {
        public void write(int b) throws IOException { throw new IOException("broken"); }
        public void write(byte[] b, int off, int len) throws IOException { throw new IOException("broken"); }
    }

    static class Compressed extends DeflaterOutputStream {
        Compressed() { super(new Broken()); }
        boolean live() {
            try { def.getBytesWritten(); return true; }
            catch (RuntimeException ended) { return false; }
        }
    }

    static class Errors extends PrintWriter {
        Errors(OutputStream out) { super(out); }
        Errors(Writer out) { super(out); }
        void flag() { setError(); }
        void clear() { clearError(); }
    }

    static void output() throws Exception {
        ByteArrayOutputStream sink = new ByteArrayOutputStream();
        Errors writer = new Errors(new PrintStream(sink));
        writer.flag();
        Errors outer = new Errors(writer);
        boolean inherited = outer.checkError();
        writer.clear();
        outer.flag();
        check(8051860, inherited && !writer.checkError() && outer.checkError());
        BufferedOutputStream buffered = new BufferedOutputStream(sink);
        buffered.write(66);
        buffered.close();
        check(4799358, fails(() -> buffered.write(65)) && fails(() -> buffered.write(new byte[]{1}))
                && sink.size() == 1 && sink.toByteArray()[0] == 66);
        ZipOutputStream zip = new ZipOutputStream(new Broken());
        check(8350647, fails(() -> zip.putNextEntry(new ZipEntry("test.txt")))
                && fails(() -> zip.write(new byte[]{1})));
        fails(zip::close);
        Compressed stream = new Compressed();
        boolean retained = fails(stream::finish) && stream.live();
        stream.close();
        check(8366032, retained && !stream.live());
        Broken destination = new Broken() {
            boolean first = true;
            public void write(byte[] b, int off, int len) throws IOException {
                if (!first) throw new IOException("broken");
                first = false;
            }
        };
        DeflaterOutputStream def = new DeflaterOutputStream(destination);
        byte[] data = new byte[2048];
        new java.util.Random(0).nextBytes(data);
        def.write(data);
        check(8364755, fails(def::close) && fails(() -> def.write(65)));
    }

    static void retryHeader() throws IOException {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        OutputStream once = new OutputStream() {
            boolean broken = true;
            public void write(int b) throws IOException {
                if (broken) {
                    broken = false;
                    throw new IOException("first byte");
                }
                bytes.write(b);
            }
        };
        try (ZipOutputStream out = new ZipOutputStream(once)) {
            if (!fails(() -> out.putNextEntry(new ZipEntry("retry")))) throw new AssertionError();
            out.putNextEntry(new ZipEntry("retry"));
            out.write(65);
            out.closeEntry();
            if (!fails(() -> out.putNextEntry(new ZipEntry("retry")))) throw new AssertionError();
        }
        try (ZipInputStream in = new ZipInputStream(new ByteArrayInputStream(bytes.toByteArray()))) {
            if (!"retry".equals(in.getNextEntry().getName()) || in.read() != 65
                    || in.read() != -1 || in.getNextEntry() != null)
                throw new AssertionError("ZIP retry");
        }
    }

    static LineNumberReader lines(String text) {
        return new LineNumberReader(new StringReader(text), 2);
    }

    static void input() throws Exception {
        LineNumberReader r = lines("\r\ntest");
        char[] one = new char[1];
        r.read(one);
        check(8230343, one[0] == '\r' && r.read() == '\n' && r.getLineNumber() == 1);
        r = lines("\r\ntest");
        r.read();
        boolean bulk = r.read(one) == 1 && one[0] == 't';
        r = lines("\r\ntest");
        r.read();
        check(8230344, bulk && r.skip(1) == 1 && r.read() == 'e');
        r = new LineNumberReader(new StringReader("\r\n") {
            public boolean ready() { return false; }
        }, 2);
        r.read();
        check(8230345, !r.ready());
        for (int capacity : new int[]{1, 2, 8}) {
            r = new LineNumberReader(new StringReader("\r\nx\ry\n"), capacity);
            if (r.read() != '\n') throw new AssertionError();
            r.mark(5);
            if (r.read(one, 0, 0) != 0 || r.read(one) != 1 || one[0] != 'x')
                throw new AssertionError("bulk after CR");
            r.reset();
            if (!"x".equals(r.readLine()) || !"y".equals(r.readLine()) || r.getLineNumber() != 3)
                throw new AssertionError("reset after CR");
        }
    }

    static void other() {
        FileSystem fs = FileSystems.getDefault();
        PathMatcher glob = fs.getPathMatcher("glob:**.csv");
        check(8398017, glob.matches(Paths.get("a\nb.csv")) && glob.matches(Paths.get("dir/a\rb.csv"))
                && !glob.matches(Paths.get("a.csvx"))
                && !fs.getPathMatcher("glob:*.csv").matches(Paths.get("dir/a.csv"))
                && !fs.getPathMatcher("regex:.*[.]csv").matches(Paths.get("a\nb.csv")));
        try {
            DateTimeFormatter fmt = new DateTimeFormatterBuilder().append(DateTimeFormatter.BASIC_ISO_DATE)
                    .appendLiteral('-').append(DateTimeFormatter.ISO_LOCAL_TIME).toFormatter();
            LocalDateTime time = LocalDateTime.of(2018, 3, 2, 17, 45, 21);
            check(8199412, LocalDateTime.parse("20180302-17:45:21", fmt).equals(time)
                    && fmt.format(time).equals("20180302-17:45:21")
                    && OffsetDateTime.parse("20180302-0530-17:45:21", fmt)
                            .equals(time.atOffset(ZoneOffset.of("-05:30"))));
        } catch (RuntimeException e) {
            System.out.println(e);
            check(8199412, false);
        }
    }

    public static void main(String[] args) throws Exception {
        output();
        input();
        other();
        retryHeader();
        if (failures != 0) throw new AssertionError(failures);
    }
}
