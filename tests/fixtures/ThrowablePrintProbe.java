import java.io.ByteArrayOutputStream;
import java.io.PrintStream;
import java.io.PrintWriter;
import java.io.StringWriter;

public class ThrowablePrintProbe extends Exception {
    private final Object sink;
    private boolean fail;

    ThrowablePrintProbe(String name, Object sink) {
        super(name);
        this.sink = sink;
        setStackTrace(new StackTraceElement[0]);
    }

    public String toString() {
        if (fail) throw new IllegalStateException("format");
        return getMessage() + "/" + Thread.holdsLock(sink);
    }

    public static void main(String[] args) {
        StringWriter text = new StringWriter();
        PrintWriter writer = new PrintWriter(text);
        ThrowablePrintProbe outer = new ThrowablePrintProbe("outer", writer);
        ThrowablePrintProbe inner = new ThrowablePrintProbe("inner", writer);
        StackTraceElement shared = new StackTraceElement("Example", "run", "Example.java", 42);
        outer.setStackTrace(new StackTraceElement[] {shared});
        inner.setStackTrace(new StackTraceElement[] {
            new StackTraceElement("Example", "close", "Example.java", 7), shared
        });
        outer.addSuppressed(inner);
        outer.addSuppressed(new ThrowablePrintProbe("destination", text));
        outer.initCause(inner);
        inner.initCause(outer);
        outer.printStackTrace(writer);
        System.out.print(text.toString());
        System.out.println(Thread.holdsLock(writer));

        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        PrintStream stream = new PrintStream(bytes);
        ThrowablePrintProbe root = new ThrowablePrintProbe("root", stream);
        ThrowablePrintProbe child = new ThrowablePrintProbe("child", stream);
        root.addSuppressed(child);
        root.addSuppressed(child);
        root.printStackTrace(stream);
        System.out.print(bytes.toString());
        System.out.println(Thread.holdsLock(stream));

        ByteArrayOutputStream other = new ByteArrayOutputStream();
        PrintStream subclass = new PrintStream(other) {};
        new ThrowablePrintProbe("subclass", subclass).printStackTrace(subclass);
        System.out.print(other.toString());

        child.fail = true;
        synchronized (stream) {
            try {
                root.printStackTrace(stream);
            } catch (IllegalStateException expected) {
                System.out.println(expected.getMessage() + "/" + Thread.holdsLock(stream));
            }
        }
        System.out.println(Thread.holdsLock(stream));
    }
}
