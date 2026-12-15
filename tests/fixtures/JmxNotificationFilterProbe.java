import java.util.ArrayList;
import java.util.Vector;
import javax.management.MBeanServerNotification;
import javax.management.Notification;
import javax.management.NotificationBroadcasterSupport;
import javax.management.NotificationFilter;
import javax.management.NotificationFilterSupport;
import javax.management.ObjectName;
import javax.management.relation.MBeanServerNotificationFilter;

public class JmxNotificationFilterProbe {
    private static final String REGISTER = MBeanServerNotification.REGISTRATION_NOTIFICATION;
    private static final String REMOVE = MBeanServerNotification.UNREGISTRATION_NOTIFICATION;

    private static void prefixes() {
        NotificationFilterSupport support = new NotificationFilterSupport();
        NotificationFilter filter = support;
        Notification change = new Notification("sample.change", "source", 1);
        System.out.println(filter.isNotificationEnabled(change));
        support.enableType("sample.");
        support.enableType("sample.");
        Vector<String> types = support.getEnabledTypes();
        System.out.println(types + "/" + filter.isNotificationEnabled(change));
        types.clear();
        types.add("sample.change.detail");
        System.out.println(filter.isNotificationEnabled(change));
        support.enableType("");
        System.out.println(filter.isNotificationEnabled(change));
        support.disableType("");
        support.disableType(null);
        types.add(null);
        System.out.println(filter.isNotificationEnabled(change));
        support.disableAllTypes();
        System.out.println(types.isEmpty());
        try { support.enableType(null); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        try { filter.isNotificationEnabled(null); }
        catch (NullPointerException e) { System.out.println(e.getClass().getName()); }
    }

    public static void main(String[] args) throws Exception {
        prefixes();
        ObjectName a = new ObjectName("sample:type=Sensor,id=1");
        ObjectName alias = new ObjectName("sample:id=1,type=Sensor");
        ObjectName b = new ObjectName("sample:type=Sensor,id=2");
        MBeanServerNotification added = new MBeanServerNotification(REGISTER, "server", 2, a);
        MBeanServerNotification removed = new MBeanServerNotification(REMOVE, "server", 3, b);
        MBeanServerNotificationFilter f = new MBeanServerNotificationFilter();
        System.out.println(f.getEnabledTypes() + "/" + f.getEnabledObjectNames() + "/" +
                f.getDisabledObjectNames() + "/" + f.isNotificationEnabled(added));
        f.enableObjectName(alias);
        f.enableObjectName(a);
        Vector<ObjectName> snapshot = f.getEnabledObjectNames();
        System.out.println(snapshot.size());
        snapshot.clear();
        System.out.println(f.isNotificationEnabled(added) + "/" + f.isNotificationEnabled(removed));
        f.disableObjectName(a);
        System.out.println(f.isNotificationEnabled(added));
        f.enableAllObjectNames();
        f.disableObjectName(b);
        f.disableObjectName(b);
        System.out.println(f.getEnabledObjectNames() + "/" + f.getDisabledObjectNames().size());
        f.getDisabledObjectNames().clear();
        System.out.println(f.isNotificationEnabled(added) + "/" + f.isNotificationEnabled(removed));
        f.enableObjectName(b);
        f.disableAllTypes();
        f.enableType("JMX.mbean.");
        System.out.println(f.isNotificationEnabled(removed));
        f.enableType(REMOVE);
        try { f.isNotificationEnabled(new Notification(REMOVE, "server", 4)); }
        catch (ClassCastException e) { System.out.println(e.getClass().getName()); }
        try { f.isNotificationEnabled(null); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        try { f.enableObjectName(null); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        NotificationBroadcasterSupport broadcaster = new NotificationBroadcasterSupport();
        ArrayList<Long> received = new ArrayList<>();
        broadcaster.addNotificationListener((n, data) -> received.add(n.getSequenceNumber()), f, null);
        broadcaster.sendNotification(added);
        broadcaster.sendNotification(removed);
        f.disableAllObjectNames();
        broadcaster.sendNotification(removed);
        f.enableObjectName(a);
        f.enableType(REGISTER);
        broadcaster.sendNotification(added);
        System.out.println(received);
    }
}
