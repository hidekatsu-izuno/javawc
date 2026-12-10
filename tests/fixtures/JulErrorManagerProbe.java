import java.io.ByteArrayOutputStream;
import java.io.PrintStream;
import java.util.logging.ErrorManager;
import java.util.logging.Handler;
import java.util.logging.LogRecord;

public final class JulErrorManagerProbe {
    private static final class ErrorHandler extends Handler {
        @Override public void publish(LogRecord record) {}
        @Override public void flush() {}
        @Override public void close() {}

        void failed(String message, Exception cause, int code) {
            reportError(message, cause, code);
        }
    }

    private static final class Trace extends RuntimeException {
        @Override public void printStackTrace() {
            System.err.println("dynamic trace");
        }
    }

    public static void main(String[] args) throws Exception {
        ErrorHandler handler = new ErrorHandler();
        ErrorManager original = handler.getErrorManager();
        System.out.println(original != null);
        try {
            handler.setErrorManager(null);
        } catch (NullPointerException expected) {
            System.out.println(handler.getErrorManager() == original);
        }
        ByteArrayOutputStream captured = new ByteArrayOutputStream();
        PrintStream previous = System.err;
        try (PrintStream replacement = new PrintStream(captured, true, "UTF-8")) {
            System.setErr(replacement);
            handler.failed("first", new Trace(), ErrorManager.WRITE_FAILURE);
            handler.failed("ignored", null, ErrorManager.CLOSE_FAILURE);
            handler.setErrorManager(new ErrorManager() {
                @Override public void error(String message, Exception cause, int code) {
                    System.out.println(message + ":" + (cause instanceof Trace) + ":" + code);
                    throw new Trace();
                }
            });
            handler.failed("delegated", new Trace(), ErrorManager.FORMAT_FAILURE);
        } finally {
            System.setErr(previous);
        }
        for (String line : captured.toString("UTF-8").split("\\r?\\n")) {
            System.out.println(line);
        }
    }
}
