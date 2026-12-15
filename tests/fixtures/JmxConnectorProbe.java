import java.util.Map;
import javax.management.*;
import javax.management.remote.*;
import javax.security.auth.Subject;

// Application-supplied provider. No network transport or RMI registry is needed.
public class JmxConnectorProbe implements JMXConnector, JMXConnectorProvider {
    private final MBeanServer server = MBeanServerFactory.newMBeanServer("local");
    private String id;

    public JMXConnector newJMXConnector(JMXServiceURL url, Map<String, ?> env) {
        id = url.getProtocol();
        return this;
    }
    public void connect() { id += "-anonymous"; }
    public void connect(Map<String, ?> env) { id += "-" + env.get(CREDENTIALS); }
    public String getConnectionId() { return id; }
    public MBeanServerConnection getMBeanServerConnection() { return server; }
    public MBeanServerConnection getMBeanServerConnection(Subject subject) {
        if (subject != null) throw new UnsupportedOperationException();
        return server;
    }
    public void close() { id = null; }
    public void addConnectionNotificationListener(NotificationListener l, NotificationFilter f, Object h) {}
    public void removeConnectionNotificationListener(NotificationListener l) throws ListenerNotFoundException {
        throw new ListenerNotFoundException();
    }
    public void removeConnectionNotificationListener(NotificationListener l, NotificationFilter f, Object h)
            throws ListenerNotFoundException { throw new ListenerNotFoundException(); }

    public static void main(String[] args) throws Exception {
        JMXConnectorProvider provider = new JmxConnectorProbe();
        JMXConnector connector = provider.newJMXConnector(new JMXServiceURL("service:jmx:mock://localhost"), null);
        connector.connect(java.util.Collections.singletonMap(CREDENTIALS, "user"));
        System.out.println(connector.getConnectionId());
        System.out.println(connector.getMBeanServerConnection(null).getDefaultDomain());
        try {
            connector.removeConnectionNotificationListener(null);
        } catch (ListenerNotFoundException e) {
            System.out.println("missing");
        }
        java.io.Closeable c = connector;
        c.close();
        System.out.println(connector.getConnectionId() == null);
        System.out.println(JMXConnector.class.getMethod("getMBeanServerConnection", Subject.class).isDefault());
        System.out.println(JMXConnector.class.getMethod("connect").getExceptionTypes()[0].getName());
        System.out.println(JMXConnectorServerMBean.class.getMethod("setMBeanServerForwarder",
                MBeanServerForwarder.class).getReturnType().getName());
        System.out.println(MBeanServer.class.isAssignableFrom(MBeanServerForwarder.class));
    }
}
