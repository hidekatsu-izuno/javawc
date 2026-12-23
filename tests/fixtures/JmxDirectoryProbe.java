import java.io.IOException;
import java.net.MalformedURLException;
import java.rmi.Remote;
import javax.management.MBeanServer;
import javax.management.MBeanServerFactory;
import javax.management.ObjectName;
import java.util.*;
import javax.management.remote.*;
import javax.management.remote.rmi.*;
import javax.naming.*;
import javax.naming.spi.InitialContextFactory;

public class JmxDirectoryProbe {
    public static class Factory implements InitialContextFactory {
        public Context getInitialContext(Hashtable<?, ?> props) throws NamingException {
            System.out.println("context " + props.get("site") + " " + props.get("override"));
            return new Directory();
        }
    }
    static Object bound;
    static boolean failUnbind;
    static class Directory extends InitialContext {
        Directory() throws NamingException { super(true); }
        public Object lookup(String name) throws NamingException {
            System.out.println("lookup " + name);
            if (name.equals("registered") && bound != null) return bound;
            if (name.equals("absent")) throw new NameNotFoundException(name);
            if (name.equals("wrong")) return "not a server";
            if (!name.equals("local/server")) throw new AssertionError(name);
            return new JmxConnectorClientProbe.Endpoint();
        }
        public void bind(String name, Object value) throws NamingException {
            System.out.println("bind " + name);
            if (bound != null) throw new NameAlreadyBoundException(name);
            bound = value;
        }
        public void rebind(String name, Object value) {
            System.out.println("rebind " + name);
            bound = value;
        }
        public void unbind(String name) throws NamingException {
            System.out.println("unbind " + name);
            if (failUnbind) throw new NamingException("failed");
            bound = null;
        }
        public void close() { System.out.println("closed"); }
    }
    static JMXServiceURL url(String path) throws Exception {
        return new JMXServiceURL("service:jmx:rmi://localhost" + path);
    }
    static class Exported extends RMIServerImpl {
        final RMIServer stub = new JmxConnectorClientProbe.Endpoint();
        boolean failClose;
        Exported() { super(null); }
        public Remote toStub() { return stub; }
        protected String getProtocol() { return "rmi"; }
        protected void export() { System.out.println("export"); }
        protected RMIConnection makeClient(String id, javax.security.auth.Subject subject) {
            throw new AssertionError();
        }
        protected void closeClient(RMIConnection client) {}
        protected void closeServer() throws IOException {
            System.out.println("close server");
            if (failClose) throw new IOException("server failed");
        }
    }
    static RMIConnectorServer server(Exported impl, Map<String, ?> env) throws Exception {
        return new RMIConnectorServer(url("/jndi/registered"), env, impl, MBeanServerFactory.newMBeanServer());
    }
    static void lifecycle(Map<String, Object> env) throws Exception {
        Exported impl = new Exported();
        RMIConnectorServer first = server(impl, env);
        first.start();
        first.start();
        System.out.println(first.getAddress() + " " + (bound == impl.stub));
        try (JMXConnector client = JMXConnectorFactory.connect(first.getAddress(), env)) {
            System.out.println(client.getConnectionId());
        }
        Exported second = new Exported();
        second.failClose = true;
        RMIConnectorServer conflict = server(second, env);
        try { conflict.start(); throw new AssertionError(); }
        catch (IOException e) {
            System.out.println("duplicate " + e.getCause().getClass().getName() + " " + conflict.isActive());
        }
        first.stop();
        first.stop();
        System.out.println("removed " + (bound == null));
        second.failClose = false;
        conflict.start();
        conflict.stop();
        Map<String,Object> options = new HashMap<>(env);
        for (Object value : new Object[]{"yes", true, "TrUe"}) {
            options.put(RMIConnectorServer.JNDI_REBIND_ATTRIBUTE, value);
            RMIConnectorServer service = server(new Exported(), options);
            try { service.start(); }
            catch (IllegalArgumentException | ClassCastException e) {
                System.out.println("property " + e.getClass().getName());
                continue;
            }
            service.stop();
        }
        failUnbind = true;
        for (boolean both : new boolean[]{false, true}) {
            Exported failing = new Exported();
            failing.failClose = both;
            RMIConnectorServer service = server(failing, options);
            service.start();
            try { service.stop(); throw new AssertionError(); }
            catch (IOException e) {
                System.out.println("stop " + service.isActive() + " " +
                    (e.getCause() == null ? e.getMessage() : e.getCause().getClass().getName()));
            }
            service.stop();
        }
    }
    static void loaders(Map<String, Object> env) throws Exception {
        MBeanServer beans = MBeanServerFactory.newMBeanServer();
        JmxLoadingProbe.Loader loader = new JmxLoadingProbe.Loader();
        ObjectName name = new ObjectName("test:type=Loader");
        beans.registerMBean(loader, name);
        String objectKey = JMXConnectorFactory.DEFAULT_CLASS_LOADER;
        String nameKey = JMXConnectorServerFactory.DEFAULT_CLASS_LOADER_NAME;
        for (Map<String, ?> settings : List.<Map<String, ?>>of(
                Map.of(), Map.of(objectKey, loader), Map.of(nameKey, name),
                Map.of(objectKey, loader, nameKey, name), Map.of(objectKey, "wrong"),
                Map.of(nameKey, "wrong"), Map.of(nameKey, new ObjectName("test:type=Absent")))) {
            Map<String, Object> options = new HashMap<>(env);
            options.putAll(settings);
            Exported impl = new Exported();
            RMIConnectorServer server = new RMIConnectorServer(url("/jndi/registered"), options, impl, beans);
            try {
                server.start();
                ClassLoader expected = settings.isEmpty() ? Thread.currentThread().getContextClassLoader() : loader;
                System.out.println("loader " + (impl.getDefaultClassLoader() == expected));
                server.stop();
            } catch (IllegalArgumentException e) {
                System.out.println(e.getCause() == null ? e.getMessage() : e.getCause().getClass().getName());
            }
        }
    }
    public static void main(String[] args) throws Exception {
        Map<String, Object> env = Map.of(Context.INITIAL_CONTEXT_FACTORY, Factory.class.getName(),
            "site", "local", "override", "original", JMXConnector.CREDENTIALS, "initial");
        JMXServiceURL address = url("/jndi/local/server;ignored");
        try (RMIConnector client = new RMIConnector(address, env)) {
            try {
                client.connect(Map.of("jmx.remote.x.check.stub", "true"));
                throw new AssertionError();
            } catch (SecurityException expected) { System.out.println("checked"); }
            client.connect(Map.of("override", "changed", JMXConnector.CREDENTIALS, "replacement"));
            client.connect();
            System.out.println(client.getConnectionId());
        }
        try (JMXConnector client = JMXConnectorFactory.connect(address, env)) {
            System.out.println(client.getMBeanServerConnection().getDefaultDomain());
        }
        JMXConnectorServer server = JMXConnectorServerFactory.newJMXConnectorServer(address, env, null);
        System.out.println(server instanceof RMIConnectorServer && !server.isActive());
        try {
            new RMIConnector(url("/jndi/absent"), env).connect();
            throw new AssertionError();
        } catch (IOException e) {
            System.out.println(e.getClass().getName() + " " + e.getCause().getClass().getName());
        }
        try {
            new RMIConnector(url("/jndi/wrong"), env).connect();
            throw new AssertionError();
        } catch (ClassCastException expected) { System.out.println("wrong type"); }
        try {
            new RMIConnector(url("/invalid"), env).connect();
            throw new AssertionError();
        } catch (MalformedURLException e) { System.out.println(e.getMessage()); }
        loaders(env);
        lifecycle(env);
    }
}
