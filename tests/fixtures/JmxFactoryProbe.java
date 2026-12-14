import java.lang.management.ManagementFactory;
import javax.management.*;

public class JmxFactoryProbe {
    public static void main(String[] args) throws Exception {
        MBeanServer platform = ManagementFactory.getPlatformMBeanServer();
        ObjectName memory = new ObjectName("java.lang:type=Memory");
        System.out.println(platform.isRegistered(memory));
        System.out.println(platform.getAttributes(memory, new String[] {"Verbose", "Unknown"}).size());
        for (MBeanAttributeInfo attr : platform.getMBeanInfo(memory).getAttributes()) {
            if (attr.getName().equals("Verbose")) {
                System.out.println(attr.getType() + "/" + attr.isReadable() + "/" + attr.isWritable() + "/" + attr.isIs());
            }
        }
        boolean verbose = ManagementFactory.getMemoryMXBean().isVerbose();
        platform.setAttribute(memory, new Attribute("Verbose", !verbose));
        System.out.println(ManagementFactory.getMemoryMXBean().isVerbose() != verbose);
        ManagementFactory.getMemoryMXBean().setVerbose(verbose);
        System.out.println(platform.getAttribute(memory, "Verbose").equals(verbose));
        AttributeList updates = new AttributeList();
        updates.add(new Attribute("Unknown", true));
        updates.add(new Attribute("Verbose", verbose));
        System.out.println(platform.setAttributes(memory, updates).size());
        MBeanServer server = MBeanServerFactory.createMBeanServer("example");
        MBeanServer other = MBeanServerFactory.newMBeanServer();
        System.out.println(server.getDefaultDomain());
        System.out.println(other.getDefaultDomain());
        System.out.println(server.getMBeanCount());
        ObjectName delegate = new ObjectName("JMImplementation:type=MBeanServerDelegate");
        System.out.println(server.getMBeanInfo(delegate).getAttributes().length);
        String id = (String)server.getAttribute(delegate, "MBeanServerId");
        System.out.println(MBeanServerFactory.findMBeanServer(id).get(0) == server);
        MBeanServerFactory.findMBeanServer(null).clear();
        System.out.println(MBeanServerFactory.findMBeanServer(null).contains(server));
        System.out.println(MBeanServerFactory.findMBeanServer(null).contains(other));
        MBeanServerFactory.releaseMBeanServer(server);
        System.out.println(MBeanServerFactory.findMBeanServer(id).isEmpty());
        try {
            MBeanServerFactory.releaseMBeanServer(server);
        } catch (IllegalArgumentException expected) {
            System.out.println("already released");
        }
    }
}
