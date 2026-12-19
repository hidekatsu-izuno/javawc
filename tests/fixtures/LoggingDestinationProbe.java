import java.nio.file.Files;
import java.nio.file.Path;
import java.util.logging.FileHandler;
import java.util.logging.Formatter;
import java.util.logging.Level;
import java.util.logging.LogRecord;
import java.util.logging.SocketHandler;
import java.util.logging.XMLFormatter;

public class LoggingDestinationProbe {
    private static final class Line extends Formatter {
        public String format(LogRecord record) {
            return record.getMessage() + "\n";
        }
    }

    private static void write(FileHandler handler, String message) {
        try {
            if (!(handler.getFormatter() instanceof XMLFormatter) || handler.getLevel() != Level.ALL)
                throw new AssertionError();
            handler.setFormatter(new Line());
            handler.publish(new LogRecord(Level.INFO, message));
        } finally {
            handler.close();
        }
    }

    public static void main(String[] args) throws Exception {
        try {
            new FileHandler("");
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {}
        try {
            new FileHandler("invalid", 100, 0);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {}
        try {
            new SocketHandler("localhost", 0);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {}
        System.out.println("invalid destinations rejected");
        if (args.length == 0) return;
        if (args.length == 2) {
            SocketHandler socket = new SocketHandler("127.0.0.1", Integer.parseInt(args[1]));
            try {
                socket.setFormatter(new Line());
                socket.setEncoding("UTF-8");
                socket.publish(new LogRecord(Level.INFO, "socket 東京"));
                socket.publish(new LogRecord(Level.WARNING, "second"));
            } finally {
                socket.close();
            }
        }
        String path = args[0] + "/records.log";
        FileHandler first = new FileHandler(path, false);
        write(new FileHandler(path, false), "concurrent");
        write(first, "first");
        System.out.print(Files.readString(Path.of(path + ".1")));
        write(new FileHandler(path, true), "second");
        System.out.print(Files.readString(Path.of(path)));
        write(new FileHandler(args[0] + "/rotate-%g.log", 1L, 2, false), "third");
        System.out.print(Files.readString(Path.of(args[0] + "/rotate-1.log")));
    }
}
