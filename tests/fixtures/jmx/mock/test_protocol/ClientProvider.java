package mock.test_protocol;

import java.util.Map;
import javax.management.*;
import javax.management.remote.*;
import javax.security.auth.Subject;

public class ClientProvider implements JMXConnectorProvider, JMXConnector {
    protected String id;
    public static Map<String, ?> input;

    public JMXConnector newJMXConnector(JMXServiceURL url, Map<String, ?> env) {
        id = "package";
        ClassLoader actual = (ClassLoader) env.get(JMXConnectorFactory.PROTOCOL_PROVIDER_CLASS_LOADER);
        Object requested = input == null ? null : input.get(JMXConnectorFactory.PROTOCOL_PROVIDER_CLASS_LOADER);
        if (requested == null) {
            System.out.println(actual == getClass().getClassLoader());
        } else {
            System.out.println(actual != requested && actual.getParent() == requested);
        }
        try {
            env.clear();
            throw new AssertionError("expected read-only environment");
        } catch (UnsupportedOperationException expected) {
            return this;
        }
    }

    public String getConnectionId() { return id; }
    public void connect() { throw new AssertionError("wrong overload"); }
    public void connect(Map<String, ?> env) {
        if (env != input) throw new AssertionError("expected original environment");
        id += "-connected";
    }
    public void close() {}
    public MBeanServerConnection getMBeanServerConnection() { return null; }
    public MBeanServerConnection getMBeanServerConnection(Subject s) { return null; }
    public void addConnectionNotificationListener(NotificationListener l, NotificationFilter f, Object h) {}
    public void removeConnectionNotificationListener(NotificationListener l) {}
    public void removeConnectionNotificationListener(NotificationListener l, NotificationFilter f, Object h) {}
}
