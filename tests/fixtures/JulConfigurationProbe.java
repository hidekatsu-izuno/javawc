import java.io.ByteArrayInputStream;
import java.io.UnsupportedEncodingException;
import java.nio.charset.StandardCharsets;
import java.util.logging.Handler;
import java.util.logging.LogManager;
import java.util.logging.LogRecord;

public final class JulConfigurationProbe {
    private static final class TestHandler extends Handler {
        @Override public void publish(LogRecord record) {}
        @Override public void flush() {}
        @Override public void close() {}
    }

    public static void main(String[] args) throws Exception {
        TestHandler handler = new TestHandler();
        System.out.println(handler.getEncoding());
        handler.setEncoding("utf8");
        System.out.println(handler.getEncoding());
        for (String name : new String[] {"no-such-java-charset", "bad encoding"}) {
            try {
                handler.setEncoding(name);
            } catch (UnsupportedEncodingException expected) {
                System.out.println(expected.getMessage() + ":" + handler.getEncoding());
            }
        }
        handler.setEncoding(null);
        System.out.println(handler.getEncoding());
        System.out.println(Handler.class.getMethod("setEncoding", String.class).getExceptionTypes()[0].getName());
        LogManager manager = LogManager.getLogManager();
        System.out.println((manager == LogManager.getLogManager()) + ":" + manager.getProperty(".level"));
        System.out.println(manager.getProperty("java.util.logging.ConsoleHandler.level"));
        System.out.println(manager.getProperty("javawc.test.custom"));
        String settings = "javawc.test.custom = shared\\ value\njavawc.test.escaped=\\u65e5\n";
        manager.readConfiguration(new ByteArrayInputStream(settings.getBytes(StandardCharsets.ISO_8859_1)));
        System.out.println(LogManager.getLogManager().getProperty("javawc.test.custom"));
        System.out.println(manager.getProperty("javawc.test.escaped"));
        System.out.println(manager.getProperty("java.util.logging.FileHandler.pattern"));
    }
}
