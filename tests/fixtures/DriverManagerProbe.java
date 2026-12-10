import java.lang.reflect.Proxy;
import java.sql.Connection;
import java.sql.Driver;
import java.sql.DriverManager;
import java.sql.DriverPropertyInfo;
import java.sql.SQLException;
import java.sql.SQLFeatureNotSupportedException;
import java.util.Enumeration;
import java.util.Properties;
import java.util.concurrent.CountDownLatch;
import java.util.logging.Logger;

public final class DriverManagerProbe {
    private static final String URL = "jdbc:probe:accepted";

    public static void main(String[] args) throws Exception {
        TestDriver first = new TestDriver("first", true);
        TestDriver second = new TestDriver("second", false);
        DriverManager.registerDriver(first, () -> System.out.println("action=first"));
        DriverManager.registerDriver(first, () -> System.out.println("action=duplicate"));
        DriverManager.registerDriver(second);
        Enumeration<Driver> before = DriverManager.getDrivers();
        System.out.println("order=" + names(DriverManager.getDrivers()));
        System.out.println("driver=" + (DriverManager.getDriver(URL) == second));
        try (Connection connection = DriverManager.getConnection(URL, "guest", "test")) {
            System.out.println("credentials=" + connection);
        }
        Properties properties = new Properties();
        properties.setProperty("user", "direct");
        try (Connection connection = DriverManager.getConnection(URL, properties)) {
            System.out.println("properties=" + connection + "/" + (second.seen == properties));
        }
        try (Connection connection = DriverManager.getConnection(URL)) {
            System.out.println("ordinary=" + connection);
        }
        failure("missing", () -> DriverManager.getConnection("jdbc:absent"));
        failure("first-error", () -> DriverManager.getConnection("jdbc:probe:failure"));
        failure("null", () -> DriverManager.getConnection(null));
        DriverManager.deregisterDriver(first);
        DriverManager.deregisterDriver(first);
        DriverManager.deregisterDriver(null);
        System.out.println("snapshot=" + names(before) + "/" + names(DriverManager.getDrivers()));
        DriverManager.deregisterDriver(second);

        TestDriver concurrent = new TestDriver("concurrent", false);
        CountDownLatch entered = new CountDownLatch(1);
        CountDownLatch started = new CountDownLatch(1);
        CountDownLatch release = new CountDownLatch(1);
        int[] calls = { 0 };
        DriverManager.registerDriver(concurrent, () -> {
            calls[0]++;
            entered.countDown();
            await(release);
        });
        Thread one = new Thread(() -> deregister(concurrent));
        Thread two = new Thread(() -> {
            started.countDown();
            deregister(concurrent);
        });
        one.start();
        entered.await();
        two.start();
        started.await();
        Thread.sleep(25);
        release.countDown();
        one.join();
        two.join();
        System.out.println("concurrency=" + calls[0] + "/" + names(DriverManager.getDrivers()));
    }

    private static String names(Enumeration<Driver> drivers) {
        StringBuilder result = new StringBuilder();
        while (drivers.hasMoreElements()) {
            if (result.length() != 0) result.append(',');
            result.append(drivers.nextElement());
        }
        return result.toString();
    }

    private static void await(CountDownLatch latch) {
        try {
            latch.await();
        } catch (InterruptedException error) {
            throw new AssertionError(error);
        }
    }

    private static void deregister(Driver driver) {
        try {
            DriverManager.deregisterDriver(driver);
        } catch (SQLException error) {
            throw new AssertionError(error);
        }
    }

    private static void failure(String label, Action action) throws Exception {
        try {
            action.run();
        } catch (SQLException error) {
            System.out.println(label + "=" + error.getSQLState() + "/" + error.getMessage());
        }
    }

    private interface Action {
        void run() throws Exception;
    }

    private static final class TestDriver implements Driver {
        private final String name;
        private final boolean failing;
        Properties seen;

        TestDriver(String name, boolean failing) {
            this.name = name;
            this.failing = failing;
        }

        public Connection connect(String url, Properties properties) throws SQLException {
            if (!url.startsWith("jdbc:probe:")) return null;
            if (failing) throw new SQLException("first connect failure", "P1000");
            if (!URL.equals(url)) return null;
            seen = properties;
            String credentials = properties.getProperty("user") + "/" + properties.getProperty("password");
            return (Connection) Proxy.newProxyInstance(DriverManagerProbe.class.getClassLoader(),
                new Class<?>[] { Connection.class },
                (object, method, args) -> method.getName().equals("toString") ? credentials : null);
        }

        public boolean acceptsURL(String url) throws SQLException {
            if (failing) throw new SQLException("acceptance failure");
            return URL.equals(url);
        }

        public DriverPropertyInfo[] getPropertyInfo(String url, Properties properties) { return null; }
        public int getMajorVersion() { return 1; }
        public int getMinorVersion() { return 0; }
        public boolean jdbcCompliant() { return false; }
        public Logger getParentLogger() throws SQLFeatureNotSupportedException { throw new SQLFeatureNotSupportedException(); }
        public boolean equals(Object other) { return other instanceof TestDriver; }
        public int hashCode() { return 1; }
        public String toString() { return name; }
    }
}
