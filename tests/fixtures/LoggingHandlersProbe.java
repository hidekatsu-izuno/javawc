import java.io.ByteArrayOutputStream;
import java.nio.charset.StandardCharsets;
import java.time.Instant;
import java.util.logging.*;

public class LoggingHandlersProbe {
    static final class Plain extends Formatter {
        public String format(LogRecord record) { return formatMessage(record) + "|"; }
        public String getHead(Handler h) { return "["; }
        public String getTail(Handler h) { return "]"; }
    }
    static LogRecord record(Level level, String text) {
        LogRecord r = new LogRecord(level, text);
        r.setSourceClassName("demo.Source");
        r.setSourceMethodName("run");
        r.setLoggerName("test");
        r.setInstant(Instant.parse("2020-01-01T00:00:00.123456789Z"));
        r.setSequenceNumber(13);
        r.setLongThreadID(7);
        return r;
    }
    public static void main(String[] args) throws Exception {
        ByteArrayOutputStream sink = new ByteArrayOutputStream();
        StreamHandler stream = new StreamHandler(sink, new Plain());
        stream.setEncoding("UTF-8");
        MemoryHandler buffer = new MemoryHandler(stream, 2, Level.WARNING);
        System.out.println(buffer.getPushLevel());
        buffer.publish(record(Level.INFO, "dropped"));
        buffer.publish(record(Level.INFO, "東京"));
        buffer.publish(record(Level.WARNING, "alert"));
        buffer.flush();
        System.out.println(sink.toString(StandardCharsets.UTF_8));
        buffer.setPushLevel(Level.SEVERE);
        buffer.publish(record(Level.WARNING, "saved"));
        buffer.push();
        buffer.push();
        buffer.close();
        System.out.println(sink.toString(StandardCharsets.UTF_8));
        System.out.println(buffer.getLevel());
        System.out.println(stream.isLoggable(record(Level.INFO, "closed")));
        System.out.println(new StreamHandler().isLoggable(record(Level.INFO, "idle")));
        try { new MemoryHandler(stream, 0, Level.INFO); }
        catch (IllegalArgumentException expected) { System.out.println("empty buffer"); }

        LogRecord r = record(Level.WARNING, "Value {0}");
        r.setParameters(new Object[]{"<&>"});
        System.setProperty("java.util.logging.SimpleFormatter.format", "%2$s/%3$s/%4$s/%5$s%n");
        System.out.print(new SimpleFormatter().format(r));
        System.clearProperty("java.util.logging.SimpleFormatter.format");
        XMLFormatter xml = new XMLFormatter();
        System.out.print(xml.getHead(stream));
        System.out.print(xml.format(r));
        System.out.print(xml.getTail(stream));
    }
}
