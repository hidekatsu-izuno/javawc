import java.io.*;
import java.lang.reflect.*;
import java.util.Base64;
import javax.management.*;
import javax.management.monitor.MonitorNotification;
import javax.management.relation.MBeanServerNotificationFilter;
import javax.management.remote.*;
import javax.management.timer.TimerNotification;

// Reference JVM only. Include objects that public constructors cannot create.
public class JmxNotificationStreams {
    static void set(Object obj, String name, Object value) throws Exception {
        Field f = obj.getClass().getDeclaredField(name);
        f.setAccessible(true);
        f.set(obj, value);
    }

    static void stream(Object... values) throws Exception {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (ObjectOutputStream out = new ObjectOutputStream(bytes)) {
            for (Object value : values) out.writeObject(value);
        }
        System.out.println(Base64.getEncoder().encodeToString(bytes.toByteArray()));
    }

    public static void main(String[] args) throws Exception {
        ObjectName name = new ObjectName("sample:type=Widget");
        Constructor<MonitorNotification> ctor = MonitorNotification.class.getDeclaredConstructor(
                String.class, Object.class, long.class, long.class, String.class,
                ObjectName.class, String.class, Object.class, Object.class);
        ctor.setAccessible(true);
        Notification change = new AttributeChangeNotification(name, 1, 2, "value", "Size", "int", 8, 9);
        Notification[] notes = {
            change,
            new MBeanServerNotification(MBeanServerNotification.REGISTRATION_NOTIFICATION, name, 3, name),
            new TimerNotification("tick", name, 4, 5, "timer", 23),
            ctor.newInstance(MonitorNotification.THRESHOLD_VALUE_EXCEEDED, name, 6L, 7L, "alert",
                    name, "Count", 51, 50),
            new JMXConnectionNotification(JMXConnectionNotification.OPENED, name, "rmi:client", 8, "open", change)
        };
        TargetedNotification[] targets = new TargetedNotification[notes.length];
        for (int i = 0; i < notes.length; i++) targets[i] = new TargetedNotification(notes[i], i + 100);
        NotificationResult result = new NotificationResult(4294967297L, 4294967312L, targets);
        change.setUserData(result);
        set(result, "targetedNotifications", targets);
        MBeanServerNotificationFilter selected = new MBeanServerNotificationFilter();
        selected.enableObjectName(name);
        MBeanServerNotificationFilter excluded = new MBeanServerNotificationFilter();
        excluded.enableAllObjectNames();
        excluded.disableObjectName(name);
        excluded.disableType(MBeanServerNotification.UNREGISTRATION_NOTIFICATION);
        stream(result, targets, new NotificationResult(3, 1, new TargetedNotification[0]),
                selected, excluded, excluded.getEnabledTypes());
        change.setUserData(null);
        for (String field : new String[]{"id", "notif"}) {
            TargetedNotification bad = new TargetedNotification(change, 7);
            set(bad, field, null);
            stream(bad);
        }
        for (String field : new String[]{"earliestSequenceNumber", "nextSequenceNumber", "targetedNotifications"}) {
            NotificationResult bad = new NotificationResult(0, 0, new TargetedNotification[0]);
            set(bad, field, field.equals("targetedNotifications") ? null : Long.valueOf(-1));
            stream(bad);
        }
    }
}
