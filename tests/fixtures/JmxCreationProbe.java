import java.rmi.MarshalledObject;
import java.util.Arrays;
import javax.management.*;
import javax.management.remote.rmi.RMIConnection;

public class JmxCreationProbe {
    public interface CounterMBean {
        int getValue();
        String getLabel();
    }
    public static class Counter implements CounterMBean {
        private final int value;
        private final String label;
        public Counter() { this(7, "default"); }
        public Counter(int v, String s) { value = v; label = s; }
        public Counter(int v) { throw new IllegalStateException("rejected"); }
        public Counter(String s) throws Exception { throw new Exception("checked"); }
        public int getValue() { return value; }
        public String getLabel() { return label; }
    }

    static void domains(String[] values) {
        Arrays.sort(values);
        System.out.println(Arrays.toString(values));
    }

    public static void main(String[] args) throws Exception {
        MBeanServer server = MBeanServerFactory.newMBeanServer("custom");
        String type = Counter.class.getName();
        ObjectName loader = new ObjectName("custom:type=Loader");
        server.registerMBean(new JmxLoadingProbe.Loader(), loader);
        ObjectName name = new ObjectName("local:type=Counter");
        Object[] values = {42, "label"};
        String[] signature = {"int", "java.lang.String"};
        domains(server.getDomains());
        System.out.println(((Counter) server.instantiate(type)).getValue());
        System.out.println(((Counter) server.instantiate(type, loader)).getLabel());
        System.out.println(((Counter) server.instantiate(type, values, signature)).getValue());
        System.out.println(((Counter) server.instantiate(type, loader, values, signature)).getLabel());
        try { server.instantiate(type, name); }
        catch (InstanceNotFoundException expected) { System.out.println("unknown loader"); }
        try { server.instantiate("missing.NoSuchBean"); }
        catch (ReflectionException e) { System.out.println(e.getCause().getClass().getName()); }
        try { server.instantiate(type, new Object[]{true}, new String[]{"boolean"}); }
        catch (ReflectionException e) { System.out.println(e.getCause().getClass().getName()); }
        try { server.instantiate(type, new Object[]{5}, new String[]{"int"}); }
        catch (RuntimeMBeanException e) { System.out.println(e.getCause().getMessage()); }
        try { server.instantiate(type, new Object[]{"bad"}, new String[]{"java.lang.String"}); }
        catch (MBeanException e) { System.out.println(e.getCause().getMessage()); }
        System.out.println(server.createMBean(type, name).getObjectName());
        System.out.println(server.getAttribute(name, "Value"));
        try { server.createMBean(type, name); }
        catch (InstanceAlreadyExistsException e) { System.out.println("duplicate"); }
        JmxRmiServerProbe.Local local = new JmxRmiServerProbe.Local();
        local.setMBeanServer(server);
        RMIConnection client = local.makeClient("local", null);
        ObjectName other = new ObjectName("local:type=Other");
        ObjectName remote = new ObjectName("remote:type=Counter");
        ObjectName last = new ObjectName("remote:type=Last");
        ObjectName unnamed = new ObjectName(":type=Default");
        MarshalledObject<Object[]> payload = new MarshalledObject<>(values);
        System.out.println(client.createMBean(type, other, null).getClassName());
        System.out.println(client.createMBean(type, remote, loader, null).getObjectName());
        System.out.println(client.createMBean(type, last, payload, signature, null).getObjectName());
        System.out.println(client.createMBean(type, unnamed, loader, payload, signature, null).getObjectName());
        System.out.println(client.getAttribute(last, "Label", null));
        System.out.println(client.getAttribute(unnamed, "Value", null));
        domains(client.getDomains(null));
        client.unregisterMBean(last, null);
        domains(server.getDomains());
        client.unregisterMBean(remote, null);
        domains(server.getDomains());
        client.close();
        local.close();
    }
}
