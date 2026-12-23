import javax.management.*;
import javax.management.remote.*;
import java.util.*;
public class OptionalJmxClient {
    public static void main(String[] args) throws Exception {
        JMXServiceURL address = new JMXServiceURL("service:jmx:rmi:///jndi/rmi://127.0.0.1:" + args[0] + "/jmxrmi");
        Map<String,Object> env = new HashMap<>();
        if (args.length > 1) {
            // TLS 1.3 can report a missing client certificate on the first read.
            try (java.net.Socket guest = SslRmiHandshakeProbe.context("client", true)
                    .getSocketFactory().createSocket("127.0.0.1", Integer.parseInt(args[0]))) {
                guest.setSoTimeout(5000);
                try {
                    guest.getOutputStream().write(new byte[]{0x4a,0x52,0x4d,0x49,0,2,0x4b});
                    guest.getOutputStream().flush();
                    if (guest.getInputStream().read() >= 0) throw new AssertionError("anonymous TLS accepted");
                } catch (javax.net.ssl.SSLException | java.net.SocketException refused) {
                    // The server rejected the handshake.
                }
            }
            System.out.println("client certificate required");
            javax.net.ssl.SSLContext.setDefault(SslRmiHandshakeProbe.context("client", false));
            env.put("com.sun.jndi.rmi.factory.socket", new javax.rmi.ssl.SslRMIClientSocketFactory());
        }
        try (JMXConnector ignored = JMXConnectorFactory.connect(address, env)) {
            throw new AssertionError("missing credentials accepted");
        } catch (SecurityException expected) { System.out.println("authentication required"); }
        env.put(JMXConnector.CREDENTIALS, new String[]{"probe","test"});
        try (JMXConnector client = JMXConnectorFactory.connect(address, env)) {
            MBeanServerConnection beans = client.getMBeanServerConnection();
            ObjectName name = new ObjectName("app:type=Sample");
            if (!beans.isRegistered(name) || !Integer.valueOf(37).equals(beans.getAttribute(name, "Count")))
                throw new AssertionError();
            if (!Boolean.TRUE.equals(beans.getAttribute(name, "Enabled"))) throw new AssertionError("Boolean");
            if (!beans.queryNames(new ObjectName("app:*"), null).contains(name)) throw new AssertionError("queryNames");
            if (beans.getMBeanCount() < 1) throw new AssertionError("count");
            if (beans.getAttributes(name, new String[]{"Count", "Enabled"}).size() != 2)
                throw new AssertionError("getAttributes");
            System.out.println(beans.getDefaultDomain());
            System.out.println("PASS JMX client");
        }
    }
}
