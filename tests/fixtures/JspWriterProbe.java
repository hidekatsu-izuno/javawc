import jakarta.servlet.jsp.JspWriter;
import jakarta.servlet.jsp.tagext.BodyContent;
import java.io.IOException;
import java.io.Reader;
import java.io.StringReader;
import java.io.Writer;

// Exercise application subclasses without bundling the JSP API in the probe.
public final class JspWriterProbe extends JspWriter {
    private int used;

    JspWriterProbe(int size, boolean auto) {
        super(size, auto);
    }

    public void write(char[] chars, int offset, int len) { used += len; }
    public int getRemaining() { return bufferSize - used; }
    public void clearBuffer() { used = 0; }
    public void clear() { clearBuffer(); }
    public void flush() { clearBuffer(); }
    public void close() {}
    public void newLine() { used++; }
    public void println() { newLine(); }
    public void print(boolean x) { print(String.valueOf(x)); }
    public void print(char x) { used++; }
    public void print(int x) { print(String.valueOf(x)); }
    public void print(long x) { print(String.valueOf(x)); }
    public void print(float x) { print(String.valueOf(x)); }
    public void print(double x) { print(String.valueOf(x)); }
    public void print(char[] x) { used += x.length; }
    public void print(String x) { used += x.length(); }
    public void print(Object x) { print(String.valueOf(x)); }
    public void println(boolean x) { print(x); newLine(); }
    public void println(char x) { print(x); newLine(); }
    public void println(int x) { print(x); newLine(); }
    public void println(long x) { print(x); newLine(); }
    public void println(float x) { print(x); newLine(); }
    public void println(double x) { print(x); newLine(); }
    public void println(char[] x) { print(x); newLine(); }
    public void println(String x) { print(x); newLine(); }
    public void println(Object x) { print(x); newLine(); }

    static final class Body extends BodyContent {
        int failure;
        StringBuilder text = new StringBuilder();
        Body(JspWriter parent) { super(parent); }
        public int getRemaining() { return 0; }
        public void clearBuffer() { text.setLength(0); }
        public void clear() throws IOException {
            if (failure == 1) throw new IOException("clear");
            if (failure == 2) throw new IllegalStateException("state");
            clearBuffer();
        }
        public void close() {}
        public String getString() { return text.toString(); }
        public Reader getReader() { return new StringReader(getString()); }
        public void writeOut(Writer writer) throws IOException { writer.write(getString()); }
        public void write(char[] c, int off, int len) { text.append(c, off, len); }
        public void newLine() { text.append('\n'); }
        public void println() { newLine(); }
        public void print(boolean x) { text.append(x); }
        public void println(boolean x) { print(x); newLine(); }
        public void print(char x) { text.append(x); }
        public void println(char x) { print(x); newLine(); }
        public void print(int x) { text.append(x); }
        public void println(int x) { print(x); newLine(); }
        public void print(long x) { text.append(x); }
        public void println(long x) { print(x); newLine(); }
        public void print(float x) { text.append(x); }
        public void println(float x) { print(x); newLine(); }
        public void print(double x) { text.append(x); }
        public void println(double x) { print(x); newLine(); }
        public void print(char[] x) { text.append(x); }
        public void println(char[] x) { print(x); newLine(); }
        public void print(String x) { text.append(x); }
        public void println(String x) { print(x); newLine(); }
        public void print(Object x) { text.append(x); }
        public void println(Object x) { print(x); newLine(); }
    }

    public static void main(String[] args) throws Exception {
        JspWriterProbe probe = new JspWriterProbe(64, false);
        JspWriter writer = probe;
        System.out.println(writer.getBufferSize());
        System.out.println(writer.isAutoFlush());
        System.out.println(probe.lock == probe);
        probe.autoFlush = true;
        probe.bufferSize = 32;
        System.out.println(writer.isAutoFlush());
        System.out.println(writer.getBufferSize());
        writer.write("xyz");
        writer.println(123);
        writer.print(true);
        System.out.println(writer.getRemaining());
        writer.clear();
        System.out.println(writer.getRemaining());
        Body body = new Body(writer);
        System.out.println(body.getEnclosingWriter() == writer);
        System.out.println(body.getBufferSize());
        System.out.println(body.isAutoFlush());
        jakarta.servlet.jsp.tagext.BodyTagSupport tag = new jakarta.servlet.jsp.tagext.BodyTagSupport();
        tag.setBodyContent(body);
        System.out.println(tag.getBodyContent() == body);
        System.out.println(tag.getPreviousOut() == writer);
        tag.release();
        System.out.println(tag.getBodyContent() == null);
        body.print("body");
        body.writeOut(writer);
        System.out.println(writer.getRemaining());
        body.clearBody();
        System.out.println(body.getString().length());
        try { body.flush(); } catch (IOException e) { System.out.println(e.getMessage()); }
        body.failure = 1;
        try { body.clearBody(); } catch (Error e) { System.out.println(e.getMessage()); }
        body.failure = 2;
        try { body.clearBody(); } catch (IllegalStateException e) { System.out.println(e.getMessage()); }
        for (String name : new String[]{"NO_BUFFER", "DEFAULT_BUFFER", "UNBOUNDED_BUFFER"}) {
            System.out.println(JspWriter.class.getField(name).getInt(null));
        }
    }
}
