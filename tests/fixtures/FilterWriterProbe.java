import java.io.*;

public class FilterWriterProbe {
    static class Sink extends Writer {
        Sink() { super(); }
        Sink(Object monitor) { super(monitor); }

        boolean lockedBy(Object monitor) { return lock == monitor; }
        public void write(int value) { System.out.println("unit " + value); }
        public void write(String text, int start, int length) {
            System.out.println("text " + text + " " + start + " " + length);
        }
        public void write(char[] data, int start, int length) {
            System.out.println("array " + new String(data, start, length));
        }
        public void flush() throws IOException { throw new IOException("flush"); }
        public void close() { System.out.println("closed"); }
    }

    static class Filter extends FilterWriter {
        Filter(Writer writer) { super(writer); }
        void replace(Writer writer) { out = writer; }
        boolean lockedBy(Writer writer) { return lock == writer; }
        public void write(int value) throws IOException { super.write(value + 1); }
    }

    static class Printer extends PrintWriter {
        Printer(Writer writer) { super(writer); }
        boolean connected(Writer writer) { return out == writer && lock == writer; }
    }

    public static void main(String[] args) throws Exception {
        Sink sink = new Sink();
        System.out.println(sink.lockedBy(sink));
        System.out.println(new Sink(sink).lockedBy(sink));
        try { new Filter(null); }
        catch (NullPointerException expected) { System.out.println(expected); }

        Filter filter = new Filter(sink);
        System.out.println(filter.lockedBy(sink));
        filter.write(65536);
        filter.write("text", 1, 2);
        filter.write("abc".toCharArray());
        filter.write("abcdef".toCharArray(), 2, 3);
        System.out.println(filter.append('a').append("01234", 1, 3).append(null) == filter);
        try { filter.flush(); }
        catch (IOException expected) { System.out.println(expected); }
        filter.close();
        filter.close();

        StringWriter result = new StringWriter();
        filter.replace(result);
        System.out.println(filter.lockedBy(sink));
        Printer printer = new Printer(filter);
        System.out.println(printer.connected(filter));
        printer.print("tail");
        printer.flush();
        filter.write('a');
        filter.close();
        System.out.println(result);

        ByteArrayOutputStream out = new ByteArrayOutputStream();
        PrintWriter print = new PrintWriter(out);
        print.print("buffered");
        print.close();
        System.out.println(out.toString("UTF-8"));
    }
}
