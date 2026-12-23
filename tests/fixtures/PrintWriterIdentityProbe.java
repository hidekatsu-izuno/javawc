import java.io.PrintWriter;
import java.io.StringWriter;

public class PrintWriterIdentityProbe {
    static final String token = new String("token");
    static final StringWriter destination = new StringWriter();

    static class Value {
        final String text;
        Value(String text) { this.text = text; }
        public String toString() {
            System.out.println("convert " + Thread.holdsLock(destination));
            return text;
        }
    }

    static class Trace extends PrintWriter {
        Trace() { super(destination); }

        public void write(String s) {
            System.out.println("write " + s + "/" + (s == token) + "/" + (s == null)
                + "/" + (s == "null") + "/" + (s == "true") + "/" + Thread.holdsLock(destination));
            if (s != null) super.write(s);
        }

        public void print(String s) {
            System.out.println("print " + (s == token) + "/" + (s == null) + "/" + Thread.holdsLock(destination));
            super.print(s);
        }

        public void println() {
            System.out.println("newline " + Thread.holdsLock(destination));
            super.println();
        }
    }

    public static void main(String[] args) {
        PrintWriter writer = new Trace();
        writer.print(token);
        writer.print((String) null);
        writer.print(true);
        writer.print(new Value(token));
        writer.print(new Value(null));
        writer.println(new Value(token));
        writer.println(new Value(null));
        System.out.println(destination.toString());
        System.out.println(Thread.holdsLock(destination));
        try {
            new PrintWriter(destination).print(new Value(null));
        } catch (NullPointerException expected) {
            System.out.println("null write");
        }
    }
}
