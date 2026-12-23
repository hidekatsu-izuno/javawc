import java.io.*;
import java.util.Base64;
import javax.management.*;
import javax.management.monitor.MonitorNotification;
import javax.management.relation.MBeanServerNotificationFilter;
import javax.management.remote.*;
import javax.management.timer.TimerNotification;

public class JmxNotificationWireProbe {
    static ObjectInputStream open(String encoded) throws IOException {
        return new ObjectInputStream(new ByteArrayInputStream(Base64.getDecoder().decode(encoded)));
    }

    static void check(boolean valid) {
        if (!valid) throw new AssertionError();
    }

    public static void main(String[] args) throws Exception {
        try (ObjectInputStream in = open(args[0])) {
            NotificationResult result = (NotificationResult)in.readObject();
            TargetedNotification[] original = (TargetedNotification[])in.readObject();
            NotificationResult empty = (NotificationResult)in.readObject();
            check(empty.getTargetedNotifications().length == 0);
            check(empty.getEarliestSequenceNumber() == 3 && empty.getNextSequenceNumber() == 1);
            check(result.getEarliestSequenceNumber() == 4294967297L && result.getNextSequenceNumber() == 4294967312L);
            TargetedNotification[] t = result.getTargetedNotifications();
            check(t.length == 5 && t[0] == original[0]);
            original[0] = null;
            check(result.getTargetedNotifications()[0] == t[0]);
            AttributeChangeNotification change = (AttributeChangeNotification)t[0].getNotification();
            Object source = change.getSource();
            for (int i = 0; i < t.length; i++) {
                check(t[i].getListenerID() == 100 + i);
                check(t[i].getNotification().getSource() == source);
            }
            check(change.getUserData() == result && change.getAttributeName().equals("Size"));
            check(change.getAttributeType().equals("int") && change.getOldValue().equals(8)
                    && change.getNewValue().equals(9));
            check(((MBeanServerNotification)t[1].getNotification()).getMBeanName() == source);
            check(((TimerNotification)t[2].getNotification()).getNotificationID() == 23);
            MonitorNotification monitor = (MonitorNotification)t[3].getNotification();
            check(monitor.getObservedObject() == source && monitor.getObservedAttribute().equals("Count"));
            check(monitor.getDerivedGauge().equals(51) && monitor.getTrigger().equals(50));
            JMXConnectionNotification con = (JMXConnectionNotification)t[4].getNotification();
            check(con.getConnectionId().equals("rmi:client") && con.getUserData() == change);
            MBeanServerNotificationFilter selected = (MBeanServerNotificationFilter)in.readObject();
            MBeanServerNotificationFilter excluded = (MBeanServerNotificationFilter)in.readObject();
            check(in.readObject() == excluded.getEnabledTypes());
            check(selected.getDisabledObjectNames() == null && excluded.getEnabledObjectNames() == null);
            check(selected.getEnabledObjectNames().get(0) == source);
            check(excluded.getDisabledObjectNames().get(0) == source);
            check(!excluded.getEnabledTypes().contains(MBeanServerNotification.UNREGISTRATION_NOTIFICATION));
            selected.getEnabledObjectNames().clear();
            excluded.getDisabledObjectNames().clear();
            Notification added = t[1].getNotification();
            check(selected.isNotificationEnabled(added) && !excluded.isNotificationEnabled(added));
            if (args.length > 1) {
                ByteArrayOutputStream bytes = new ByteArrayOutputStream();
                try (ObjectOutputStream out = new ObjectOutputStream(bytes)) {
                    out.writeObject(result);
                    out.writeObject(t);
                    out.writeObject(empty);
                    out.writeObject(selected);
                    out.writeObject(excluded);
                    out.writeObject(excluded.getEnabledTypes());
                }
                System.out.println(Base64.getEncoder().encodeToString(bytes.toByteArray()));
            }
            selected.disableObjectName((ObjectName)source);
            excluded.enableObjectName((ObjectName)source);
            check(!selected.isNotificationEnabled(added) && excluded.isNotificationEnabled(added));
        }
        for (int i = 1; i < args.length; i++) {
            try (ObjectInputStream in = open(args[i])) {
                in.readObject();
                throw new AssertionError("accepted malformed notification");
            } catch (InvalidObjectException expected) {
                System.out.println(expected.getMessage());
            }
        }
        System.out.println("PASS");
    }
}
