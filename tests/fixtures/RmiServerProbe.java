import java.io.*;
import java.rmi.server.*;
import java.util.logging.*;

public final class RmiServerProbe extends RemoteServer {
    private static final class Recorder extends Handler {
        int count;
        public void publish(LogRecord r) {
            System.out.println(r.getLoggerName() + "/" + r.getLevel() + "/"
                    + r.getSourceClassName() + "/" + r.getSourceMethodName() + "/" + r.getMessage());
            count++;
        }
        public void flush() {}
        public void close() {}
    }

    public static void main(String[] args) throws Exception {
        Logger logger = Logger.getLogger("sun.rmi.server.call");
        logger.setUseParentHandlers(false);
        Recorder records = new Recorder();
        logger.addHandler(records);
        System.out.println(new RmiServerProbe().getRef() == null);
        try {
            RemoteServer.getClientHost();
        } catch (ServerNotActiveException e) {
            System.out.println(e.getMessage());
        }
        System.out.println(getLog() == null);
        ByteArrayOutputStream first = new ByteArrayOutputStream();
        ByteArrayOutputStream second = new ByteArrayOutputStream();
        setLog(first);
        PrintStream out = getLog();
        System.out.println(out);
        System.out.println(logger.getLevel());
        out.print("in");
        out.flush();
        System.out.println(first.size());
        out.print("put\r");
        out.print("\nnext\n");
        System.out.println(records.count);
        System.out.println(first.toString().contains("LogStream print"));
        System.out.println(first.toString().contains("INFO: main: input"));
        setLog(second);
        System.out.println(getLog() == out);
        out.println("both");
        System.out.println(first.toString().contains("main: both"));
        System.out.println(second.toString().contains("main: both"));
        setLog(null);
        System.out.println(getLog() == null);
        out.println("last");
        System.out.println(first.toString().contains("main: last"));
        System.out.println(second.toString().contains("main: last"));
        setLog(second);
        System.out.println(getLog() == out);
        logger.setLevel(Level.OFF);
        out.println("off");
        System.out.println(records.count);
        System.out.println(second.toString().contains("main: off"));
        setLog(null);
        logger.removeHandler(records);
    }
}
