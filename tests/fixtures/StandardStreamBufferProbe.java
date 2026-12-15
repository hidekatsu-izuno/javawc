import java.io.*;

public final class StandardStreamBufferProbe {
    private static final class Capture extends ByteArrayOutputStream {
        int writes;
        public synchronized void write(int b) {
            ++writes;
            super.write(b);
        }
    }

    public static void main(String[] args) throws Exception {
        InputStream input = System.in;
        PrintStream out = System.out;
        PrintStream err = System.err;
        try {
            Capture bytes = new Capture();
            ByteArrayOutputStream errors = new ByteArrayOutputStream();
            System.setOut(new PrintStream(new BufferedOutputStream(
                    new FilterOutputStream(bytes)), true, "UTF-8"));
            System.setErr(new PrintStream(errors, true, "UTF-8"));
            System.setIn(new BufferedInputStream(new ByteArrayInputStream(new byte[]{65, 66})));
            System.out.write(System.in.read());
            System.out.write(System.in.read());
            System.out.flush();
            System.err.print("warning");
            out.println(bytes.toString("UTF-8") + "/" + bytes.writes);
            out.println(errors.size() + "/" + errors.toString("UTF-8"));
            out.println(System.in.read());
        } finally {
            System.setIn(input);
            System.setOut(out);
            System.setErr(err);
        }
    }
}
