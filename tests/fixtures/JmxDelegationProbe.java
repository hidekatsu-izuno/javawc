import java.util.Map;
import javax.management.*;
import javax.management.remote.JMXConnector;
import javax.security.auth.Subject;

// Leave getMBeanServerConnection(Subject) to the Java 23+ interface default.
public class JmxDelegationProbe implements JMXConnector {
    public MBeanServerConnection getMBeanServerConnection() {
        return MBeanServerFactory.newMBeanServer("delegation");
    }
    public void connect() {}
    public void connect(Map<String, ?> env) {}
    public String getConnectionId() { return "local"; }
    public void close() {}
    public void addConnectionNotificationListener(NotificationListener l, NotificationFilter f, Object h) {}
    public void removeConnectionNotificationListener(NotificationListener l) {}
    public void removeConnectionNotificationListener(NotificationListener l, NotificationFilter f, Object h) {}

    @SuppressWarnings("removal")
    public static void main(String[] args) throws Exception {
        JMXConnector connector = new JmxDelegationProbe();
        System.out.println(connector.getMBeanServerConnection(null).getDefaultDomain());
        try {
            connector.getMBeanServerConnection(new Subject());
            throw new AssertionError();
        } catch (UnsupportedOperationException e) {
            System.out.println(e.getMessage());
        }
    }
}
