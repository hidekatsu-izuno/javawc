import java.lang.management.ManagementFactory;
import java.util.Hashtable;
import java.util.Set;
import javax.management.Attribute;
import javax.management.AttributeList;
import javax.management.DynamicMBean;
import javax.management.InstanceAlreadyExistsException;
import javax.management.InstanceNotFoundException;
import javax.management.MBeanInfo;
import javax.management.MBeanRegistration;
import javax.management.MBeanServer;
import javax.management.MalformedObjectNameException;
import javax.management.ObjectInstance;
import javax.management.ObjectName;
import javax.management.QueryExp;

public final class JmxDynamicServerProbe {
    public static void main(String[] args) throws Exception {
        ObjectName ordered = new ObjectName("sample:b=2,a=1");
        ObjectName sorted = new ObjectName("sample:a=1,b=2");
        System.out.println("name=" + ordered + "/" + ordered.getCanonicalName() + "/"
                + ordered.getDomain() + "/" + ordered.getKeyPropertyListString() + "/"
                + ordered.getCanonicalKeyPropertyListString());
        System.out.println("identity=" + ordered.equals(sorted) + "/"
                + (ordered.hashCode() == sorted.hashCode()) + "/" + ordered.compareTo(sorted)
                + "/" + (ObjectName.getInstance(ordered) == ordered));
        Hashtable<String, String> properties = ordered.getKeyPropertyList();
        properties.put("a", "updated");
        System.out.println("properties=" + ordered.getKeyProperty("a") + "/" + ordered.getKeyProperty("missing")
                + "/" + ObjectName.getInstance("sample", properties).getCanonicalName()
                + "/" + ObjectName.getInstance("sample", "empty", ""));
        ObjectName pattern = ObjectName.getInstance("sam?le:*,a=?");
        System.out.println("pattern=" + pattern + "/" + pattern.isDomainPattern() + "/"
                + pattern.isPropertyListPattern() + "/" + pattern.isPropertyValuePattern()
                + "/" + pattern.isPropertyValuePattern("a") + "/" + pattern.apply(ordered)
                + "/" + ordered.apply(pattern));
        System.out.println("wildcard=" + new ObjectName("").apply(ordered)
                + "/" + pattern.apply(new ObjectName("sample:b=3,a=long")));
        String quoted = ObjectName.quote("a,b\n*?\\\"猫😀");
        ObjectName literal = new ObjectName("sample:value=" + quoted);
        System.out.println("quoted=" + literal.getKeyProperty("value") + "/"
                + ObjectName.unquote(quoted).equals("a,b\n*?\\\"猫😀") + "/" + literal.isPattern());
        try {
            new ObjectName("sample:dup=1,dup=2");
        } catch (MalformedObjectNameException exception) {
            System.out.println("malformed=" + exception.getClass().getSimpleName());
        }

        MBeanServer server = ManagementFactory.getPlatformMBeanServer();
        System.out.println("server=" + (server == ManagementFactory.getPlatformMBeanServer())
                + "/" + server.getDefaultDomain());
        int initialCount = server.getMBeanCount();
        Bean bean = new Bean();
        ObjectName beanName = new ObjectName("javawc.probe:name=first,type=Dynamic");
        ObjectInstance registered = server.registerMBean(bean, beanName);
        ObjectName alias = new ObjectName("javawc.probe:type=Dynamic,name=first");
        System.out.println("register=" + registered.equals(server.getObjectInstance(alias))
                + "/" + registered.getClassName() + "/" + managedKeys(server, alias)
                + "/" + (server.getMBeanCount() - initialCount) + "/" + bean.lifecycle);
        try {
            server.registerMBean(new Bean(), alias);
        } catch (InstanceAlreadyExistsException exception) {
            System.out.println("duplicate=" + exception.getClass().getSimpleName());
        }
        server.setAttribute(alias, new Attribute("Count", 3));
        AttributeList values = server.getAttributes(alias, new String[] {"Count"});
        System.out.println("attribute=" + server.getAttribute(alias, "Count") + "/"
                + ((Attribute) values.get(0)).getValue() + "/" + values.asList().size());
        System.out.println("invoke=" + server.invoke(alias, "increment", new Object[] {4},
                new String[] {"int"}) + "/" + server.getMBeanInfo(alias).getAttributes().length);
        ObjectName query = new ObjectName("javawc.probe:type=Dynamic,*");
        Set<ObjectName> matches = server.queryNames(query, new BoundQuery());
        System.out.println("query=" + matches.size() + "/" + matches.contains(beanName)
                + "/" + server.queryMBeans(query, null).contains(registered));

        server.unregisterMBean(alias);
        System.out.println("unregister=" + server.isRegistered(alias) + "/"
                + (server.getMBeanCount() - initialCount) + "/" + bean.lifecycle);
        try {
            server.invoke(alias, "increment", null, null);
        } catch (InstanceNotFoundException exception) {
            System.out.println("missing=" + exception.getClass().getSimpleName());
        }
    }

    private static String managedKeys(MBeanServer server, ObjectName name) {
        return name.getKeyProperty("type") + "/" + server.isRegistered(name);
    }

    private static final class BoundQuery implements QueryExp {
        private MBeanServer server;

        public void setMBeanServer(MBeanServer server) {
            this.server = server;
        }

        public boolean apply(ObjectName name) {
            return server != null && "first".equals(name.getKeyProperty("name"));
        }
    }

    private static final class Bean implements DynamicMBean, MBeanRegistration {
        private int count;
        private String lifecycle = "";

        public Object getAttribute(String name) {
            return count;
        }

        public void setAttribute(Attribute attribute) {
            count = (Integer) attribute.getValue();
        }

        public AttributeList getAttributes(String[] names) {
            AttributeList result = new AttributeList();
            for (String name : names) {
                result.add(new Attribute(name, count));
            }
            return result;
        }

        public AttributeList setAttributes(AttributeList attributes) {
            for (Attribute attribute : attributes.asList()) {
                setAttribute(attribute);
            }
            return attributes;
        }

        public Object invoke(String action, Object[] arguments, String[] signature) {
            count += (Integer) arguments[0];
            return count;
        }

        public MBeanInfo getMBeanInfo() {
            return new MBeanInfo("FixtureBean", "fixture", null, null, null, null);
        }

        public ObjectName preRegister(MBeanServer server, ObjectName name) {
            lifecycle += "pre/";
            return name;
        }

        public void postRegister(Boolean registered) {
            lifecycle += registered + "/";
        }

        public void preDeregister() {
            lifecycle += "remove/";
        }

        public void postDeregister() {
            lifecycle += "removed";
        }
    }
}
