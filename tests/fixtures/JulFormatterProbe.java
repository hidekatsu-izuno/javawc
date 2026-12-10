import java.util.ListResourceBundle;
import java.util.logging.Formatter;
import java.util.logging.Handler;
import java.util.logging.Level;
import java.util.logging.LogRecord;

public final class JulFormatterProbe {
    private static final class MessageFormatter extends Formatter {
        @Override public String format(LogRecord record) {
            return "[" + formatMessage(record) + "]";
        }
    }

    private static final class EmptyHandler extends Handler {
        @Override public void publish(LogRecord record) {}
        @Override public void flush() {}
        @Override public void close() {}
    }

    public static void main(String[] args) {
        MessageFormatter formatter = new MessageFormatter();
        EmptyHandler handler = new EmptyHandler();
        System.out.println(formatter.getHead(null).isEmpty() + ":" + formatter.getTail(handler).isEmpty());
        System.out.println(handler.getFormatter() == null);
        handler.setFormatter(formatter);
        System.out.println(handler.getFormatter() == formatter);
        try {
            handler.setFormatter(null);
        } catch (NullPointerException expected) {
            System.out.println(expected.getClass().getSimpleName() + ":" + (handler.getFormatter() == formatter));
        }
        LogRecord record = new LogRecord(Level.INFO, "hello-key");
        record.setResourceBundle(new ListResourceBundle() {
            @Override protected Object[][] getContents() {
                return new Object[][] {{"hello-key", "hello, {0}"}, {"plain-key", "plain''"}};
            }
        });
        System.out.println(formatter.format(record));
        record.setParameters(new Object[] {"Java", 1, 2, 3, "four"});
        System.out.println(formatter.format(record));
        record.setMessage("plain-key");
        System.out.println(formatter.format(record));
        record.setMessage("missing {0}");
        System.out.println(formatter.format(record));
        record.setMessage("four {4}, raw''");
        System.out.println(formatter.format(record));
        record.setMessage("broken {0,unknown}");
        System.out.println(formatter.format(record));
        record.setResourceBundle(null);
        record.setMessage(null);
        System.out.println(formatter.formatMessage(record) == null);
        LogRecord failingParameters = new LogRecord(Level.WARNING, "ignore {0}") {
            @Override public Object[] getParameters() { throw new IllegalStateException("parameters"); }
        };
        System.out.println(formatter.format(failingParameters));
        LogRecord errorParameters = new LogRecord(Level.WARNING, "ignore {0}") {
            @Override public Object[] getParameters() { throw new AssertionError("parameters"); }
        };
        try {
            formatter.format(errorParameters);
        } catch (AssertionError expected) {
            System.out.println(expected.getMessage());
        }
    }
}
