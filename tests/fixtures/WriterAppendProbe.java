import java.io.*;
import java.lang.reflect.Method;

public class WriterAppendProbe {
    static class Out extends Writer {
        String log = "";
        final Writer alternate = new StringWriter();
        public void write(char[] b, int off, int len) {
            log += "[" + new String(b, off, len) + "]";
        }
        public Writer append(CharSequence s) throws IOException {
            log += "+";
            super.append(s);
            return alternate;
        }
        public void flush() {}
        public void close() {}
    }

    static class Print extends PrintWriter {
        final PrintWriter alternate = new PrintWriter(new StringWriter());
        Print(Writer sink) { super(sink); }
        public PrintWriter append(CharSequence s) {
            print("!");
            super.append(s);
            return alternate;
        }
    }

    static void ranges(Writer out) throws IOException {
        Appendable a = out;
        System.out.println(out.append("abcd", 1, 3) == out);
        System.out.println(a.append(null, 1, 4) == out);
        System.out.println(a.append(new StringBuilder("xyz"), 0, 2) == a);
        System.out.println(a.append('c') == a);
        try {
            a.append(null, 0, 5);
            throw new AssertionError();
        } catch (IndexOutOfBoundsException expected) {
            System.out.println("bounds");
        }
    }

    static void methods(Class<?> owner) {
        int count = 0, bridges = 0, declaredIO = 0;
        for (Method m : owner.getDeclaredMethods()) {
            if (!m.getName().equals("append")) continue;
            count++;
            if (m.isSynthetic() && m.isBridge()) bridges++;
            Class<?>[] errors = m.getExceptionTypes();
            if (errors.length == 1 && errors[0] == IOException.class) declaredIO++;
        }
        System.out.println(count + "/" + bridges + "/" + declaredIO);
    }

    public static void main(String[] args) throws IOException {
        Out out = new Out();
        ranges(out);
        System.out.println(out.log);
        Out sink = new Out();
        Print print = new Print(sink);
        ranges(print);
        System.out.println(print.append("print", 2, 4) == print);
        System.out.println(sink.log);
        methods(Appendable.class);
        methods(Writer.class);
        methods(PrintWriter.class);
    }
}
