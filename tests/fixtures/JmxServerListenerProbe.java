import java.lang.management.ManagementFactory;
import javax.management.*;

public final class JmxServerListenerProbe {
    public static final class Bean extends NotificationBroadcasterSupport
            implements DynamicMBean, NotificationListener {
        public MBeanInfo getMBeanInfo() {
            return new MBeanInfo(getClass().getName(), "bean", null, null, null, null);
        }
        public Object getAttribute(String key) { return null; }
        public void setAttribute(Attribute value) {}
        public AttributeList getAttributes(String[] keys) { return new AttributeList(); }
        public AttributeList setAttributes(AttributeList attributes) { return attributes; }
        public Object invoke(String name, Object[] args, String[] types) { return null; }

        public void handleNotification(Notification notification, Object handback) {
            System.out.println(notification.getSource() + "/" + notification.getSequenceNumber() + "/" + handback);
        }

        void publish(Object source, long sequence) {
            sendNotification(new Notification("sample", source, sequence));
        }
    }

    public static void main(String[] args) throws Exception {
        MBeanServer server = ManagementFactory.getPlatformMBeanServer();
        MBeanServerConnection connection = server;
        ObjectName name = new ObjectName("test:type=Emitter");
        ObjectName sink = new ObjectName("test:type=Sink");
        Bean emitter = new Bean();
        Bean listener = new Bean();
        server.registerMBean(emitter, name);
        server.registerMBean(listener, sink);
        NotificationFilter filter = notification -> notification.getSequenceNumber() > 0;
        connection.addNotificationListener(name, listener, filter, "first");
        server.addNotificationListener(name, sink, null, "second");
        emitter.publish(emitter, 0);
        emitter.publish(emitter, 1);
        try {
            server.removeNotificationListener(name, listener, filter, new String("first"));
            throw new AssertionError();
        } catch (ListenerNotFoundException expected) {
            System.out.println("handback identity");
        }
        connection.removeNotificationListener(name, sink, filter, "first");
        emitter.publish("external", 2);
        server.removeNotificationListener(name, listener);
        emitter.publish(emitter, 3);
        try {
            connection.removeNotificationListener(name, sink);
            throw new AssertionError();
        } catch (ListenerNotFoundException expected) {
            System.out.println("removed");
        }
        server.unregisterMBean(sink);
        try {
            server.removeNotificationListener(name, sink);
            throw new AssertionError();
        } catch (ListenerNotFoundException expected) {
            System.out.println(expected.getCause().getClass().getName());
        }
        server.unregisterMBean(name);
        try {
            server.addNotificationListener(name, listener, null, null);
            throw new AssertionError();
        } catch (InstanceNotFoundException expected) {
            System.out.println("no source");
        }
    }
}
