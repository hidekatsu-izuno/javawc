import java.io.InputStream;
import java.io.PrintWriter;
import java.lang.invoke.MethodHandles;
import java.sql.Connection;
import java.sql.Driver;
import java.sql.DriverManager;
import java.sql.DriverPropertyInfo;
import java.util.Properties;
import java.util.logging.Level;
import java.util.logging.LogManager;
import java.util.logging.LogRecord;
import java.util.logging.Logger;

public final class SharedServiceStateProbe {
    public interface Access {
        Object[] update() throws Exception;
    }

    public static class LocalDriver implements Driver {
        public boolean acceptsURL(String url) { return false; }
        public Connection connect(String url, Properties info) { return null; }
        public DriverPropertyInfo[] getPropertyInfo(String url, Properties info) { return new DriverPropertyInfo[0]; }
        public int getMajorVersion() { return 1; }
        public int getMinorVersion() { return 0; }
        public boolean jdbcCompliant() { return false; }
        public Logger getParentLogger() { return Logger.getGlobal(); }
    }

    public static void main(String[] args) throws Exception {
        Class<?> body;
        try (InputStream in = SharedServiceStateProbe.class.getResourceAsStream("/services.bin")) {
            body = MethodHandles.lookup().defineClass(in.readAllBytes());
        }
        Access remote = (Access) body.getConstructor().newInstance();
        Logger logger = Logger.getLogger("javawc.shared.service");
        logger.setLevel(Level.WARNING);
        LogManager manager = LogManager.getLogManager();
        LocalDriver driver = new LocalDriver();
        DriverManager.registerDriver(driver);
        DriverManager.setLoginTimeout(7);
        PrintWriter writer = new PrintWriter(new java.io.StringWriter());
        DriverManager.setLogWriter(writer);
        long first = new LogRecord(Level.INFO, "local").getSequenceNumber();
        Object[] result = remote.update();
        long last = new LogRecord(Level.INFO, "last").getSequenceNumber();
        long middle = (Long) result[3];
        System.out.println("registry " + (result[0] == manager) + "/" + (result[1] == logger));
        System.out.println("level " + (result[2] == Level.WARNING) + "/" + (logger.getLevel() == Level.FINE));
        System.out.println("sequence " + (first < middle && middle < last));
        System.out.println("settings " + result[4] + "/" + (result[5] == writer)
                + "/" + DriverManager.getLoginTimeout() + "/" + (DriverManager.getLogWriter() == null));
        System.out.println("driver " + (result[6] == driver) + "/" + !DriverManager.getDrivers().hasMoreElements());
    }
}

class SharedServiceBody implements SharedServiceStateProbe.Access {
    public SharedServiceBody() {}

    public Object[] update() throws Exception {
        Logger logger = Logger.getLogger("javawc.shared.service");
        Level before = logger.getLevel();
        logger.setLevel(Level.FINE);
        long sequence = new LogRecord(Level.INFO, "remote").getSequenceNumber();
        int timeout = DriverManager.getLoginTimeout();
        PrintWriter writer = DriverManager.getLogWriter();
        DriverManager.setLoginTimeout(19);
        DriverManager.setLogWriter(null);
        Driver driver = DriverManager.getDrivers().nextElement();
        DriverManager.deregisterDriver(driver);
        return new Object[] {LogManager.getLogManager(), logger, before, sequence, timeout, writer, driver};
    }
}
