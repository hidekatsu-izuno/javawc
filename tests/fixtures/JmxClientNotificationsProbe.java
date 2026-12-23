import java.io.IOException;
import javax.management.*;
import javax.management.remote.*;
import javax.management.remote.rmi.*;

public class JmxClientNotificationsProbe {
    public interface SourceMBean { void emit(String type); }
    public static class Source extends NotificationBroadcasterSupport implements SourceMBean {
        private long sequence;
        public void emit(String type) { sendNotification(new Notification(type, this, ++sequence)); }
    }
    static class Endpoint implements RMIServer {
        final JmxRmiServerProbe.Local local = new JmxRmiServerProbe.Local();
        public String getVersion() { return "1.0"; }
        public RMIConnection newClient(Object credentials) throws IOException {
            return local.makeClient("local-notifications", null);
        }
    }
    static class Receiver implements NotificationListener {
        final Object first = new Object();
        final Object second = new Object();
        volatile int a, b;
        volatile boolean bad;
        public void handleNotification(Notification n, Object token) {
            if (token == first && n.getType().equals("allowed")) a++;
            else if (token == second) b++;
            else bad = true;
        }
        void await(int x, int y) throws Exception {
            for (int i = 0; i < 500 && !bad && (a < x || b < y); i++) Thread.sleep(10);
            if (bad || a != x || b != y) throw new AssertionError(a + "/" + b + "/" + bad);
            System.out.println(a + "/" + b);
        }
    }

    // Report two deterministic gaps rather than relying on racing a real
    // buffer overflow against the client's notification thread.
    static class GapEndpoint extends Endpoint {
        public RMIConnection newClient(Object credentials) throws IOException {
            return new RMIConnectionImpl(local, "gaps", null, null, null) {
                public NotificationResult fetchNotifications(long start, int max, long timeout)
                        throws IOException {
                    long next = start < 0 ? 10 : start == 10 ? 11 : start == 11 ? 14 : start;
                    if (next == start) return null;
                    return new NotificationResult(next, next, new TargetedNotification[0]);
                }
            };
        }
    }
    static class Gaps implements NotificationListener {
        volatile int count;
        public void handleNotification(Notification n, Object token) {
            if (!JMXConnectionNotification.NOTIFS_LOST.equals(n.getType())) return;
            System.out.println(n.getSequenceNumber() + "/" + n.getUserData() + "/" + n.getMessage());
            count++;
        }
    }
    static void gaps() throws Exception {
        GapEndpoint endpoint = new GapEndpoint();
        MBeanServer server = MBeanServerFactory.newMBeanServer();
        ObjectName name = new ObjectName("sample:type=Source");
        server.registerMBean(new Source(), name);
        endpoint.local.setMBeanServer(server);
        Gaps listener = new Gaps();
        try (RMIConnector connector = new RMIConnector(endpoint, null)) {
            connector.addConnectionNotificationListener(listener, null, null);
            connector.connect();
            connector.getMBeanServerConnection().addNotificationListener(name, listener, null, null);
            for (int i = 0; i < 500 && listener.count < 2; i++) Thread.sleep(10);
            if (listener.count != 2) throw new AssertionError(listener.count);
        } finally {
            endpoint.local.close();
        }
    }

    public static void main(String[] args) throws Exception {
        gaps();
        Endpoint endpoint = new Endpoint();
        MBeanServer server = MBeanServerFactory.newMBeanServer();
        ObjectName name = new ObjectName("sample:type=Source,id=1");
        ObjectName alias = new ObjectName("sample:id=1,type=Source");
        Source source = new Source();
        server.registerMBean(source, name);
        endpoint.local.setMBeanServer(server);
        Receiver listener = new Receiver();
        RMIConnector connector = new RMIConnector(endpoint, null);
        try {
            connector.connect();
            MBeanServerConnection view = connector.getMBeanServerConnection();
            NotificationFilterSupport filter = new NotificationFilterSupport();
            filter.enableType("allowed");
            view.addNotificationListener(name, listener, filter, listener.first);
            filter.disableAllTypes(); // server already received its own copy
            view.addNotificationListener(name, listener, null, listener.second);
            source.emit("other");
            source.emit("allowed");
            listener.await(1, 2);
            try {
                view.removeNotificationListener(alias, listener, filter, new Object());
                throw new AssertionError("wrong handback");
            } catch (ListenerNotFoundException expected) { System.out.println("identity"); }
            view.removeNotificationListener(alias, listener, filter, listener.first);
            source.emit("allowed");
            listener.await(1, 3);
            view.addNotificationListener(name, listener, null, listener.second);
            source.emit("other");
            listener.await(1, 5);
            view.removeNotificationListener(name, listener);
            try {
                view.removeNotificationListener(name, listener);
                throw new AssertionError("removed twice");
            } catch (ListenerNotFoundException expected) { System.out.println("removed"); }
            source.emit("other");
            NotificationListener throwing = (n, h) -> { throw new IllegalStateException("callback"); };
            view.addNotificationListener(name, throwing, null, null);
            view.addNotificationListener(name, listener, null, listener.second);
            source.emit("other");
            listener.await(1, 6);
            // Use a second broadcaster as a barrier after the delegate's
            // removal event. A new bean with the same name must start clean.
            ObjectName markerName = new ObjectName("sample:type=Marker");
            Source marker = new Source();
            server.registerMBean(marker, markerName);
            view.addNotificationListener(markerName, listener, null, listener.second);
            server.unregisterMBean(name);
            marker.emit("barrier");
            listener.await(1, 7);
            source = new Source();
            server.registerMBean(source, name);
            source.emit("other");
            marker.emit("barrier");
            listener.await(1, 8);
            try {
                view.removeNotificationListener(name, listener);
                throw new AssertionError("old listener");
            } catch (ListenerNotFoundException expected) { System.out.println("unregistered"); }
            connector.close();
            marker.emit("other");
            Thread.sleep(150);
            listener.await(1, 8);
            try {
                view.addNotificationListener(name, listener, null, null);
                throw new AssertionError("reopened");
            } catch (IOException expected) { System.out.println("closed"); }
        } finally {
            connector.close();
            endpoint.local.close();
        }
    }
}
