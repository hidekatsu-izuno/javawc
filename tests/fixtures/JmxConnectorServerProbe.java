import java.io.IOException;
import java.lang.reflect.*;
import java.net.MalformedURLException;
import java.util.*;
import javax.management.*;
import javax.management.remote.*;
import mock.test_protocol.ServerProvider.Local;
import static javax.management.remote.JMXConnectorServerFactory.*;

@SuppressWarnings("removal")
public class JmxConnectorServerProbe implements JMXConnectorServerProvider, NotificationListener {
    public JMXConnectorServer newJMXConnectorServer(JMXServiceURL url, Map<String, ?> env,
                                                     MBeanServer server) throws IOException {
        if (!url.getProtocol().equals("local")) throw new MalformedURLException();
        return new Local(server, url, env);
    }

    public void handleNotification(Notification note, Object expectedSource) {
        JMXConnectionNotification n = (JMXConnectionNotification) note;
        System.out.println(n.getType() + "/" + n.getConnectionId() + "/" + n.getSequenceNumber()
                + "/" + n.getMessage() + "/" + n.getUserData() + "/" + (n.getSource() == expectedSource));
    }

    static void invalid(Local local, int index) throws Exception {
        try {
            switch (index) {
                case 0: local.open(null); break;
                case 1: local.close(null); break;
                case 2: local.fail(null); break;
                case 3: local.preRegister(null, null); break;
                case 4: local.setMBeanServerForwarder(null); break;
                case 5: local.toJMXConnector(null); break;
                case 6: new SubjectDelegationPermission("foo", ""); break;
                case 7: new SubjectDelegationPermission("", "bad"); break;
                case 8: new SubjectDelegationPermission(null); break;
                case 9: JMXConnectorServerFactory.newJMXConnectorServer(new JMXServiceURL("service:jmx:none://localhost"), null, null); break;
            }
            throw new AssertionError(index);
        } catch (RuntimeException | IOException e) {
            System.out.println(e);
        }
    }

    static class Forwarder implements InvocationHandler {
        MBeanServer target;

        public Object invoke(Object proxy, Method method, Object[] args) {
            if (method.getName().equals("setMBeanServer")) target = (MBeanServer) args[0];
            return null;
        }

        MBeanServerForwarder create() {
            return (MBeanServerForwarder) Proxy.newProxyInstance(getClass().getClassLoader(),
                    new Class<?>[]{MBeanServerForwarder.class}, this);
        }
    }

    public static void main(String[] args) throws Exception {
        MBeanServer server = MBeanServerFactory.newMBeanServer("server");
        JmxConnectorServerProbe listener = new JmxConnectorServerProbe();
        Local local = new Local();
        for (int i=0; i<10; i++) invalid(local, i);
        SubjectDelegationPermission p = new SubjectDelegationPermission("org.example.*", null);
        System.out.println(p.implies(new SubjectDelegationPermission("org.example.User")) + "/" + p.getName());
        ObjectName name = new ObjectName("domain:type=Server");
        System.out.println(local.getMBeanServer() == null);
        System.out.println(local.preRegister(server, name) == name);
        local.postRegister(true);
        System.out.println(local.getMBeanServer() == server);
        MBeanNotificationInfo[] info = local.getNotificationInfo();
        System.out.println(info.length + "/" + info[0].getName() + "/" + info[0].getDescription());
        System.out.println(Arrays.toString(info[0].getNotifTypes()));
        local.addNotificationListener(listener, null, name);
        local.start();
        local.open("one");
        local.open("two");
        local.open("one");
        local.getConnectionIds()[0] = "changed";
        System.out.println(Arrays.toString(local.getConnectionIds()));
        local.close("one");
        local.fail("absent");
        System.out.println(Arrays.toString(local.getConnectionIds()));
        local.fail("two");
        local.preDeregister();
        local.postDeregister();
        System.out.println(local.isActive() + "/" + (local.getMBeanServer() == server));

        Local managed = new Local();
        server.registerMBean(managed, name);
        System.out.println(managed.getMBeanServer() == server);
        server.invoke(name, "start", null, null);
        System.out.println(server.getAttribute(name, "Active"));
        managed.open("managed");
        System.out.println(Arrays.toString((String[]) server.getAttribute(name, "ConnectionIds")));
        System.out.println(server.getMBeanInfo(name).getNotifications().length);
        server.unregisterMBean(name);
        System.out.println(managed.isActive());

        Map<String,Object> env = new HashMap<>();
        env.put(PROTOCOL_PROVIDER_PACKAGES, "absent|mock");
        JMXServiceURL url = new JMXServiceURL("service:jmx:test-protocol://localhost");
        Local bound = (Local) JMXConnectorServerFactory.newJMXConnectorServer(url, env, server);
        System.out.println(bound.getMBeanServer() == server && bound.getAddress() == url);
        System.out.println(env.size() + "/" + bound.getAttributes().size());
        bound.preRegister(server, name);
        bound.addNotificationListener(listener, null, bound);
        bound.open("bound");
        bound.start();
        System.out.println(bound.toJMXConnector(env).getConnectionId());
        bound.preDeregister();
        bound.postDeregister();
        System.out.println(bound.isActive());
        JMXConnectorServer service = JMXConnectorServerFactory.newJMXConnectorServer(new JMXServiceURL("service:jmx:local://localhost"), null, server);
        System.out.println(service.getAddress() + "/" + (service.getMBeanServer() == server));
        Forwarder first = new Forwarder();
        Forwarder second = new Forwarder();
        MBeanServerForwarder a = first.create();
        MBeanServerForwarder b = second.create();
        service.setMBeanServerForwarder(a);
        service.setMBeanServerForwarder(b);
        System.out.println(first.target == server && second.target == a && service.getMBeanServer() == b);
    }
}
