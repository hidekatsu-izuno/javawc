import java.io.*;
import java.util.logging.*;

public class LoggingHandlerConfigProbe {
    private static void describe(Logger logger) {
        Handler[] handlers = logger.getHandlers();
        System.out.println(logger.getName() + "/" + handlers.length + "/" + logger.getUseParentHandlers());
        for (Handler h : handlers) {
            System.out.println(h.getClass().getName() + "/" + h.getLevel() + "/"
                + (h.getFormatter() == null ? "-" : h.getFormatter().getClass().getName()));
        }
    }
    private static void load(String s) throws Exception {
        LogManager.getLogManager().readConfiguration(new ByteArrayInputStream(s.getBytes("ISO-8859-1")));
    }
    public static void main(String[] args) throws Exception {
        Logger root = Logger.getLogger("");
        describe(root);
        String handlers = "handlers=java.util.logging.ConsoleHandler, java.util.logging.ConsoleHandler\n"
             + "java.util.logging.ConsoleHandler.level=WARNING\n"
             + "java.util.logging.ConsoleHandler.formatter=java.util.logging.XMLFormatter\n"
             + "test.handlers=java.util.logging.ConsoleHandler\ntest.useParentHandlers=false\n";
        load(handlers);
        Logger named = Logger.getLogger("test");
        describe(named);
        describe(root);
        System.out.println(root.getHandlers()[0] == root.getHandlers()[0]);
        root.removeHandler(root.getHandlers()[0]);
        describe(root);
        load("");
        describe(root);
        describe(named);
        load(handlers);
        describe(root);
        describe(named);
        LogManager.getLogManager().reset();
        describe(root);
        load("handlers=java.util.logging.ConsoleHandler\n");
        Handler extra = new ConsoleHandler();
        root.addHandler(extra);
        describe(root);
    }
}
