import java.io.*;
import java.rmi.server.LogStream;

@SuppressWarnings("deprecation")
public class RmiLogStreamProbe {
    private static void line(ByteArrayOutputStream out, String expected) throws Exception {
        String text = out.toString("ISO-8859-1");
        String suffix = ":events:" + Thread.currentThread().getName() + ":" + expected + "\n";
        if (!text.endsWith(suffix) || text.length() == suffix.length()
                || text.indexOf('\n') != text.length() - 1)
            throw new AssertionError(text);
        out.reset();
        System.out.println("line " + expected.length());
    }

    public static void main(String[] args) throws Exception {
        for (String s : new String[]{null, "", "S", "siLent", "bri", "vErBoSe", "+42",
                "-14", "2147483648", "VERBOSE!", " BRIEF", "?"})
            System.out.println(LogStream.parseLevel(s));

        PrintStream initial = LogStream.getDefaultStream();
        System.out.println(initial == System.err);
        ByteArrayOutputStream a = new ByteArrayOutputStream();
        PrintStream target = new PrintStream(a);
        LogStream.setDefaultStream(target);
        LogStream log = LogStream.log("events");
        System.out.println(log);
        System.out.println(log == LogStream.log(new String("events")));
        System.out.println(log.getOutputStream() == target);
        LogStream.setDefaultStream(initial);
        System.out.println(LogStream.log("another").getOutputStream() == initial);
        System.out.println(log.getOutputStream() == target);
        log.print("hello");
        log.flush();
        System.out.println(a.size());
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        log.setOutputStream(b);
        log.println(" world");
        line(b, "hello world");
        System.out.println(a.size());
        log.write(new byte[]{0, 65, -1, 10, 0}, 1, 3);
        line(b, "A\u00ff");
        log.write(null, -1, 0);
        try {
            log.write(new byte[]{66}, 0, 2);
        } catch (ArrayIndexOutOfBoundsException ok) {
            System.out.println("bounds");
        }
        log.write(10);
        line(b, "B");
        log.setOutputStream(new OutputStream() {
            public void write(int value) throws IOException { throw new IOException(); }
        });
        log.println("discard");
        System.out.println(log.checkError());
        log.setOutputStream(b);
        log.println("next");
        line(b, "next");
        try {
            log.setOutputStream(null);
        } catch (NullPointerException ok) {
            System.out.println(log.getOutputStream() == null);
        }
        LogStream.setDefaultStream(null);
        System.out.println(LogStream.getDefaultStream() == null);
        try {
            LogStream.log("missing");
        } catch (NullPointerException ok) {
            System.out.println("no default");
        }
        LogStream.setDefaultStream(initial);
        System.out.println(LogStream.log("missing").getOutputStream() == initial);
    }
}
