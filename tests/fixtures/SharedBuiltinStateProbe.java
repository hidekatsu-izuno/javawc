package imagestate;

import java.io.BufferedInputStream;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.FilterOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.io.PrintStream;
import java.lang.invoke.MethodHandles;
import java.nio.charset.Charset;
import java.nio.charset.StandardCharsets;
import java.util.Locale;

public final class SharedBuiltinStateProbe {
    private static final class Capture extends OutputStream {
        private final StringBuilder contents = new StringBuilder();

        @Override
        public void write(int value) {
            contents.append((char) value);
        }
    }

    public static final class Body {
        private static ByteArrayOutputStream capture;

        public static boolean initial(PrintStream out, PrintStream err, InputStream in, Charset charset) {
            return System.out == out && System.err == err && System.in == in
                    && Charset.defaultCharset() == charset
                    && Charset.forName("UTF-8") == StandardCharsets.UTF_8;
        }

        public static int readAndPrint() throws Exception {
            System.out.print("hidden");
            System.err.print("hidden-error");
            return System.in.read();
        }

        public static void replace() {
            capture = new ByteArrayOutputStream();
            System.setOut(new PrintStream(capture));
            System.setIn(new ByteArrayInputStream(new byte[] {57}));
        }

        public static String captured() throws Exception {
            return capture.toString("UTF-8");
        }

        public static void clear() {
            System.setOut(null);
            System.setErr(null);
            System.setIn(null);
        }

        public static String locale() {
            String before = Locale.getDefault().toLanguageTag() + ":"
                    + Locale.getDefault(Locale.Category.FORMAT).toLanguageTag() + ":"
                    + Locale.getDefault(Locale.Category.DISPLAY).toLanguageTag()
                    + ":" + (Locale.getDefault() == Locale.FRANCE);
            Locale.setDefault(Locale.Category.DISPLAY, Locale.JAPAN);
            return before;
        }
    }

    public static void main(String[] args) throws Exception {
        byte[] classfile;
        try (InputStream input = SharedBuiltinStateProbe.class.getResourceAsStream("/state-body.bin")) {
            classfile = input.readAllBytes();
        }
        Class<?> body = MethodHandles.lookup().defineHiddenClass(classfile, false).lookupClass();
        PrintStream out = System.out;
        PrintStream err = System.err;
        InputStream in = System.in;
        out.println("initial:" + body.getMethod("initial", PrintStream.class, PrintStream.class,
                InputStream.class, Charset.class).invoke(null, out, err, in, Charset.defaultCharset()));
        Capture captured = new Capture();
        Capture errors = new Capture();
        try {
            System.setOut(new PrintStream(new FilterOutputStream(captured)));
            System.setErr(new PrintStream(errors));
            System.setIn(new BufferedInputStream(new ByteArrayInputStream(new byte[] {41, 43})));
            System.out.print("root:");
            Object remote = body.getMethod("readAndPrint").invoke(null);
            out.println("root assignment:" + captured.contents + ":" + errors.contents + ":"
                    + remote + ":" + System.in.read());
            body.getMethod("replace").invoke(null);
            System.out.print("root-through-hidden");
            out.println("hidden assignment:" + body.getMethod("captured").invoke(null)
                    + ":" + System.in.read());
            body.getMethod("clear").invoke(null);
            out.println("null:" + (System.out == null) + ":" + (System.err == null)
                    + ":" + (System.in == null));
        } finally {
            System.setOut(out);
            System.setErr(err);
            System.setIn(in);
        }
        Locale.setDefault(Locale.FRANCE);
        Locale.setDefault(Locale.Category.FORMAT, Locale.GERMANY);
        out.println("locale before:" + body.getMethod("locale").invoke(null));
        out.println("locale after:" + Locale.getDefault(Locale.Category.DISPLAY).toLanguageTag()
                + ":" + (Locale.getDefault(Locale.Category.DISPLAY) == Locale.JAPAN));
    }
}
