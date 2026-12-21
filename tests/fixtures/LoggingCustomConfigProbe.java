import java.io.*;
import java.util.logging.*;

public class LoggingCustomConfigProbe {
    public static class Capture extends Handler {
        public void publish(LogRecord r) { System.out.println("capture " + r.getMessage()); }
        public void flush() {}
        public void close() { System.out.println("closed"); }
    }

    public static class Line extends Formatter {
        public String format(LogRecord record) { return "line=" + record.getMessage() + "\n"; }
    }

    public static class Accept implements Filter {
        public boolean isLoggable(LogRecord record) { return "yes".equals(record.getMessage()); }
    }

    public static void main(String[] args) throws Exception {
        ByteArrayOutputStream output = new ByteArrayOutputStream();
        PrintStream previous = System.err;
        System.setErr(new PrintStream(output, true, "UTF-8"));
        try {
            String config = "handlers=" + Capture.class.getName() + ", java.util.logging.ConsoleHandler\n"
                 + "java.util.logging.ConsoleHandler.formatter=" + Line.class.getName() + "\n"
                 + "java.util.logging.ConsoleHandler.filter=" + Accept.class.getName() + "\n"
                 + "java.util.logging.ConsoleHandler.encoding=UTF-8\n";
            LogManager.getLogManager().readConfiguration(new ByteArrayInputStream(config.getBytes("ISO-8859-1")));
            Logger logger = Logger.getLogger("");
            System.out.println(logger.getHandlers().length);
            logger.info("no");
            logger.info("yes");
            LogManager.getLogManager().reset();
        } finally {
            System.setErr(previous);
        }
        System.out.print(output.toString("UTF-8"));
    }
}
