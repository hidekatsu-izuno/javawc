import java.lang.reflect.*;
import javax.management.*;
import javax.management.remote.*;
import javax.management.remote.rmi.*;

public class JmxRmiForwarderProbe {
    static final class Forwarder implements InvocationHandler {
        MBeanServer target;
        public Object invoke(Object proxy, Method method, Object[] args) throws Exception {
            if (method.getName().equals("setMBeanServer")) {
                target = (MBeanServer) args[0];
                return null;
            }
            if (method.getName().equals("getMBeanServer")) return target;
            if (method.getName().equals("getClassLoaderRepository")) return target.getClassLoaderRepository();
            if (method.getName().equals("getDefaultDomain")) return "via-" + target.getDefaultDomain();
            throw new UnsupportedOperationException(method.getName());
        }
        MBeanServerForwarder create() {
            return (MBeanServerForwarder) Proxy.newProxyInstance(getClass().getClassLoader(),
                new Class<?>[]{MBeanServerForwarder.class}, this);
        }
    }
    static final class Endpoint implements RMIServer {
        public String getVersion() { return "1.0"; }
        public RMIConnection newClient(Object credentials) { return null; }
        public String toString() { return "direct"; }
    }
    public static void main(String[] args) throws Exception {
        JMXServiceURL address = new JMXServiceURL("service:jmx:rmi://localhost:9999");
        System.out.println(new RMIConnector(address, null).toString());
        System.out.println(new RMIConnector(new Endpoint(), null).toString());
        JmxRmiServerProbe.Local local = new JmxRmiServerProbe.Local();
        MBeanServer server = MBeanServerFactory.newMBeanServer("original");
        RMIConnectorServer connector = new RMIConnectorServer(address, null, local, server);
        try { connector.setMBeanServerForwarder(null); }
        catch (IllegalArgumentException e) { System.out.println("invalid"); }
        Forwarder first = new Forwarder();
        MBeanServerForwarder one = first.create();
        connector.setMBeanServerForwarder(one);
        System.out.println(first.target == server);
        System.out.println(local.getMBeanServer() == one);
        Forwarder second = new Forwarder();
        MBeanServerForwarder two = second.create();
        connector.setMBeanServerForwarder(two);
        System.out.println(second.target == one);
        System.out.println(local.getMBeanServer() == two);
        RMIConnection conn = local.makeClient("session-1", null);
        String text = conn.toString();
        System.out.println(text.startsWith(conn.getClass().getName() + "@"));
        System.out.println(text.endsWith(": connectionId=session-1"));
        System.out.println(conn.getDefaultDomain(null));
        conn.close();
        local.close();
    }
}
