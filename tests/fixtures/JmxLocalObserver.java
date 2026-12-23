package observer;

import java.lang.management.ManagementFactory;
import java.util.function.IntConsumer;
import javax.management.*;

// A separate dependency with no compile-time reference to the application.
public final class JmxLocalObserver implements AutoCloseable, NotificationListener {
    private final MBeanServer server = ManagementFactory.getPlatformMBeanServer();
    private final ObjectName target;
    private final IntConsumer callback;

    public JmxLocalObserver(ObjectName target, IntConsumer callback) throws Exception {
        this.target = target;
        this.callback = callback;
        server.addNotificationListener(target, this, null, null);
    }
    public int value() throws Exception {
        return (Integer) server.getAttribute(target, "Value");
    }
    public void add(int amount) throws Exception {
        server.invoke(target, "add", new Object[]{amount}, new String[]{"int"});
    }
    public void handleNotification(Notification event, Object handback) {
        if ("counter.changed".equals(event.getType()))
            callback.accept((Integer) event.getUserData());
    }
    public void close() throws Exception {
        server.removeNotificationListener(target, this);
    }
}
