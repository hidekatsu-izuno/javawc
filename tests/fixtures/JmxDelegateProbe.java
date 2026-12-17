import javax.management.*;

public class JmxDelegateProbe {
    public static class LocalDelegate extends MBeanServerDelegate {
        public String getImplementationName() { return "local"; }
    }
    public interface ItemMBean { int getValue(); }
    public static class Item implements ItemMBean, MBeanRegistration {
        MBeanServer outer;
        public int getValue() { return 7; }
        public ObjectName preRegister(MBeanServer server, ObjectName name) {
            outer = server;
            return name;
        }
        public void postRegister(Boolean done) {}
        public void preDeregister() {}
        public void postDeregister() {}
    }
    static class Recorder implements NotificationListener {
        public void handleNotification(Notification n, Object handback) {
            System.out.println(handback + "/" + n.getSequenceNumber() + "/" + n.getType());
        }
    }

    public static void main(String[] args) throws Exception {
        MBeanServerBuilder builder = new MBeanServerBuilder();
        MBeanServerDelegate first = builder.newMBeanServerDelegate();
        MBeanServerDelegateMBean view = first;
        System.out.println(view.getSpecificationName() + "/" + view.getSpecificationVersion());
        System.out.println(view.getSpecificationVendor());
        System.out.println(!view.getImplementationVersion().isEmpty()
            && !view.getImplementationName().isEmpty() && !view.getImplementationVendor().isEmpty());
        System.out.println(!view.getMBeanServerId().equals(builder.newMBeanServerDelegate().getMBeanServerId()));
        ObjectName name = MBeanServerDelegate.DELEGATE_NAME;
        System.out.println(name);
        MBeanNotificationInfo[] infos = first.getNotificationInfo();
        System.out.println(infos.length + "/" + infos[0].getName());
        for (String type : infos[0].getNotifTypes()) System.out.println(type);
        infos[0] = null;
        System.out.println(first.getNotificationInfo()[0] != null);

        Recorder recorder = new Recorder();
        first.addNotificationListener(recorder, null, "direct");
        first.sendNotification(new Notification("zero", first, 0));
        first.sendNotification(new Notification("positive", first, 42));
        first.sendNotification(new Notification("negative", first, -1));
        first.removeNotificationListener(recorder, null, "direct");
        try { first.removeNotificationListener(recorder); }
        catch (ListenerNotFoundException expected) { System.out.println("removed"); }

        LocalDelegate local = new LocalDelegate();
        local.addNotificationListener(recorder, null, "delegate");
        MBeanServer outer = MBeanServerFactory.newMBeanServer();
        MBeanServer server = builder.newMBeanServer("items", outer, local);
        System.out.println(server.getDefaultDomain() + "/" + server.isRegistered(name));
        System.out.println(server.getAttribute(name, "ImplementationName"));
        System.out.println(local.getMBeanServerId().equals(server.getAttribute(name, "MBeanServerId")));
        server.addNotificationListener(name, recorder, null, "server");
        Item item = new Item();
        ObjectName itemName = new ObjectName("items:type=Item");
        server.registerMBean(item, itemName);
        System.out.println(item.outer == outer);
        server.removeNotificationListener(name, recorder);
        server.unregisterMBean(itemName);
        local.removeNotificationListener(recorder);
        System.out.println(builder.newMBeanServer(null, null, null).getDefaultDomain());
    }
}
