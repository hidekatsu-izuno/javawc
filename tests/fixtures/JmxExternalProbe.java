import java.rmi.registry.LocateRegistry;
import java.util.*;
import javax.management.*;
import javax.management.remote.*;
import javax.management.remote.rmi.*;

public class JmxExternalProbe {
    public static void main(String[] args) throws Exception {
        JMXConnector client;
        if ("registry".equals(args[1])) {
            RMIServer stub = (RMIServer) LocateRegistry.getRegistry(
                    "127.0.0.1", Integer.parseInt(args[0])).lookup("jmxrmi");
            client = new RMIConnector(stub, null);
        } else {
            JMXServiceURL url = new JMXServiceURL("service:jmx:rmi:///jndi/rmi://127.0.0.1:"
                    + args[0] + "/jmxrmi");
            client = JMXConnectorFactory.newJMXConnector(url, null);
        }
        try {
            client.connect();
            throw new AssertionError("anonymous connection accepted");
        } catch (SecurityException expected) {
            System.out.println("authentication required");
        }
        Map<String,Object> env = new HashMap<>();
        env.put(JMXConnector.CREDENTIALS, new String[]{"probe", "local"});
        client.connect(env);
        try {
            MBeanServerConnection remote = client.getMBeanServerConnection();
            ObjectName name = new ObjectName("remote:type=Counter");
            System.out.println(remote.getDefaultDomain());
            System.out.println(remote.isRegistered(name));
            remote.setAttribute(name, new Attribute("Count", 37));
            System.out.println(remote.getAttribute(name, "Count"));
            System.out.println(remote.invoke(name, "add", new Object[]{5}, new String[]{"int"}));
            System.out.println(remote.getAttribute(name, "Count"));
        } finally {
            client.close();
        }
        try {
            client.getMBeanServerConnection();
            throw new AssertionError("connection still available");
        } catch (java.io.IOException closed) {
            System.out.println("closed");
        }
    }
}
