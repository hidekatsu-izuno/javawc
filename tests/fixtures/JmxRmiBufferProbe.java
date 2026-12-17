import java.rmi.MarshalledObject;
import java.util.Arrays;
import javax.management.*;
import javax.management.remote.*;
import javax.management.remote.rmi.RMIConnection;

public class JmxRmiBufferProbe {
    public interface SourceMBean {
        void fire(String type);
    }
    public static class Source extends NotificationBroadcasterSupport implements SourceMBean {
        private long sequence;
        public void fire(String type) {
            sendNotification(new Notification(type, this, ++sequence));
        }
    }
    static void show(NotificationResult result, Integer[] ids) {
        TargetedNotification[] events = result.getTargetedNotifications();
        String[] lines = new String[events.length];
        for (int i=0; i<events.length; i++) {
            Notification n = events[i].getNotification();
            int slot = events[i].getListenerID().equals(ids[0]) ? 0 : 1;
            lines[i] = n.getType() + "/" + n.getSequenceNumber() + "/" + slot;
        }
        Arrays.sort(lines);
        System.out.println(Arrays.toString(lines));
    }

    public static void main(String[] args) throws Exception {
        MBeanServer server = MBeanServerFactory.newMBeanServer();
        ObjectName name = new ObjectName("events:type=Source");
        ObjectName missing = new ObjectName("events:type=Missing");
        Source source = new Source();
        server.registerMBean(source, name);
        JmxRmiServerProbe.Local endpoint = new JmxRmiServerProbe.Local();
        endpoint.setMBeanServer(server);
        RMIConnection conn = endpoint.makeClient("events", null);
        ObjectName[] pair = {name, name};
        try { conn.addNotificationListeners(pair, new MarshalledObject[1], null); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        try { conn.addNotificationListeners(new ObjectName[]{name, missing}, new MarshalledObject[2], null); }
        catch (InstanceNotFoundException e) { System.out.println("missing"); }
        NotificationFilterSupport onlyA = new NotificationFilterSupport();
        onlyA.enableType("a");
        MarshalledObject<?>[] filters = {null, new MarshalledObject<>(onlyA)};
        AttributeChangeNotificationFilter attributes = new AttributeChangeNotificationFilter();
        attributes.enableAttribute("Count");
        MarshalledObject<AttributeChangeNotificationFilter> saved = new MarshalledObject<>(attributes);
        attributes.disableAllAttributes();
        System.out.println(saved.get().getEnabledAttributes());
        Integer[] ids = conn.addNotificationListeners(pair, filters, null);
        System.out.println(ids.length + "/" + ids[0].equals(ids[1]));
        NotificationResult initial = conn.fetchNotifications(-1, 0, 0);
        long start = initial.getNextSequenceNumber();
        System.out.println(start >= initial.getEarliestSequenceNumber());
        source.fire("a");
        source.fire("b");
        NotificationResult zero = conn.fetchNotifications(start, 0, 0);
        System.out.println(zero.getNextSequenceNumber() == start);
        NotificationResult first = conn.fetchNotifications(start, 1, 0);
        show(first, ids);
        show(conn.fetchNotifications(start, 1, 0), ids);
        NotificationResult second = conn.fetchNotifications(first.getNextSequenceNumber(), 1, 0);
        show(second, ids);
        conn.removeNotificationListeners(name, new Integer[]{ids[0]}, null);
        source.fire("b");
        source.fire("a");
        NotificationResult third = conn.fetchNotifications(second.getNextSequenceNumber(), 1, 0);
        show(third, ids);
        show(conn.fetchNotifications(third.getNextSequenceNumber(), 3, 5), ids);
        try { conn.removeNotificationListeners(name, new Integer[]{ids[0]}, null); }
        catch (ListenerNotFoundException e) { System.out.println("unknown listener"); }
        try { conn.fetchNotifications(0, -1, 0); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        conn.removeNotificationListeners(name, new Integer[]{ids[1]}, null);
        source.fire("a");
        show(conn.fetchNotifications(third.getNextSequenceNumber(), 1, 0), ids);
        // Exercise wraparound and a stale cursor, independent of the initial clock.
        Integer[] all = conn.addNotificationListeners(new ObjectName[]{name}, new MarshalledObject[1], null);
        long before = conn.fetchNotifications(-1, 0, 0).getNextSequenceNumber();
        for (int i=0; i<1005; ++i) source.fire("burst");
        NotificationResult tail = conn.fetchNotifications(before, 1, 0);
        System.out.println(tail.getEarliestSequenceNumber() - before);
        show(tail, all);
        conn.close();
        System.out.println(conn.fetchNotifications(-1, 0, 0) == null);
        endpoint.close();
    }
}
