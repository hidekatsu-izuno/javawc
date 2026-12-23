import java.lang.management.ManagementFactory;
import javax.management.*;
import observer.JmxLocalObserver;

public class JmxLocalObserverProbe {
    public interface CounterMBean {
        int getValue();
        void add(int amount);
    }
    public static class Counter extends NotificationBroadcasterSupport implements CounterMBean {
        private int value = 4;
        private long sequence;
        public int getValue() { return value; }
        public void add(int amount) {
            value += amount;
            Notification event = new Notification("counter.changed", this, ++sequence);
            event.setUserData(value);
            sendNotification(event);
        }
    }
    public static void main(String[] args) throws Exception {
        MBeanServer server = ManagementFactory.getPlatformMBeanServer();
        ObjectName target = new ObjectName("sample:type=Counter");
        Counter counter = new Counter();
        server.registerMBean(counter, target);
        int[] calls = {0};
        try {
            try (JmxLocalObserver observer = new JmxLocalObserver(target, value -> {
                calls[0]++;
                System.out.println("callback " + value);
            })) {
                System.out.println("before " + observer.value());
                observer.add(3);
                counter.add(5);
                System.out.println("after " + observer.value());
            }
            counter.add(1);
            if (calls[0] != 2 || counter.getValue() != 13) throw new AssertionError();
            System.out.println("detached");
        } finally {
            server.unregisterMBean(target);
        }
    }
}
