import java.io.*;
import java.lang.reflect.Method;
import java.rmi.*;
import java.rmi.server.*;
import java.util.Map;
import javax.management.*;
import javax.management.remote.*;
import javax.management.remote.rmi.*;
import javax.security.auth.Subject;

@SuppressWarnings({"deprecation", "removal"})
public class JmxRmiServerProbe {
    static final class Local extends RMIServerImpl {
        int closed;
        Local() { super(null); }
        public Remote toStub() { return this; }
        protected String getProtocol() { return "local"; }
        protected void export() {}
        protected RMIConnection makeClient(String id, Subject subject) {
            return new RMIConnectionImpl(this, id, null, subject, null);
        }
        protected void clientClosed(RMIConnection client) { closed++; }
        protected void closeClient(RMIConnection client) {}
        protected void closeServer() { closed++; }
    }

    public static final class Reference implements RemoteRef {
        public Object invoke(Remote stub, Method m, Object[] args, long hash) throws Exception {
            System.out.println(m.getName() + "/" + hash + "/" + (args == null ? -1 : args.length));
            if (m.getName().equals("isRegistered")) return Boolean.TRUE;
            if (m.getName().equals("fetchNotifications")) {
                System.out.println(args[0] + "/" + args[1] + "/" + args[2]);
                return null;
            }
            if (m.getName().equals("close")) throw new Exception("unexpected");
            return "via-ref";
        }
        public RemoteCall newCall(RemoteObject o, Operation[] ops, int i, long h) { return null; }
        public void invoke(RemoteCall c) {}
        public void done(RemoteCall c) {}
        public String getRefClass(ObjectOutput out) { return ""; }
        public int remoteHashCode() { return 1; }
        public boolean remoteEquals(RemoteRef r) { return r == this; }
        public String remoteToString() { return "reference"; }
        public void writeExternal(ObjectOutput out) {}
        public void readExternal(ObjectInput in) {}
    }

    public static void main(String[] args) throws Exception {
        Local local = new Local();
        try { local.newClient(null); }
        catch (IllegalStateException e) { System.out.println(e.getMessage()); }
        MBeanServer server = MBeanServerFactory.newMBeanServer("probe");
        local.setMBeanServer(server);
        System.out.println(local.getMBeanServer() == server);
        local.setDefaultClassLoader(null);
        System.out.println(local.getDefaultClassLoader() == null);
        System.out.println(local.getVersion().startsWith("1.0 java_runtime_"));
        try { new RMIConnectionImpl(local, null, null, null, null); }
        catch (NullPointerException e) { System.out.println(e.getMessage()); }
        RMIConnection client = local.makeClient("local-123", null);
        System.out.println(client.getConnectionId());
        System.out.println(client.getDefaultDomain(null));
        System.out.println(client.getMBeanCount(null).equals(server.getMBeanCount()));
        ObjectName missing = new ObjectName("probe:name=missing");
        System.out.println(client.isRegistered(missing, null));
        System.out.println(client.queryNames(missing, null, null).size());
        client.close();
        client.close();
        local.close();
        System.out.println(local.closed);

        try { new RMIJRMPServerImpl(-1, null, null, null); }
        catch (IllegalArgumentException e) { System.out.println("bad port"); }
        JMXServiceURL url = new JMXServiceURL("service:jmx:rmi://localhost:9999");
        RMIConnectorServer connector = new RMIConnectorServer(url, Map.of("probe.key", "value"), server);
        System.out.println(connector.getMBeanServer() == server);
        System.out.println(connector.getAttributes().get("probe.key"));
        System.out.println(connector.getAddress() + "/" + connector.isActive());
        try { connector.toJMXConnector(null); }
        catch (IllegalStateException e) { System.out.println(e.getMessage()); }
        connector.stop();
        connector.stop();

        Reference ref = new Reference();
        System.out.println(new RMIServerImpl_Stub(ref).getVersion());
        RMIConnection stub = new RMIConnectionImpl_Stub(ref);
        System.out.println(stub.isRegistered(missing, null));
        stub.fetchNotifications(42L, 3, 99L);
        try { stub.close(); }
        catch (UnexpectedException e) { System.out.println(e.getCause().getMessage()); }
    }
}
