import java.util.Arrays;
import javax.management.*;
import javax.management.monitor.*;
import javax.management.openmbean.*;

@SuppressWarnings("deprecation")
public class JmxMonitorProbe {
    public interface SensorMBean {
        int getCount();
        long getStep();
        String getState();
    }
    public static class Sensor implements SensorMBean {
        private long step;
        public int getCount() { return 37; }
        public synchronized long getStep() { return step += 3; }
        public String getState() { return "ready"; }
    }

    private static void sample() throws Exception {
        MBeanServer server = MBeanServerFactory.newMBeanServer();
        ObjectName sensor = new ObjectName("beans:type=Sensor");
        ObjectName name = new ObjectName("beans:type=Monitor");
        server.registerMBean(new Sensor(), sensor);
        CounterMonitor counter = new CounterMonitor();
        GaugeMonitor gauge = new GaugeMonitor();
        StringMonitor strings = new StringMonitor();
        Monitor[] monitors = {counter, gauge, strings};
        String[] attributes = {"Count", "Step", "State"};
        gauge.setDifferenceMode(true);
        for (int i = 0; i < monitors.length; i++) {
            Monitor m = monitors[i];
            server.registerMBean(m, name);
            m.setObservedAttribute(attributes[i]);
            m.setGranularityPeriod(100);
            m.addObservedObject(sensor);
            System.out.println(server.getAttribute(name, "ObservedAttribute") + "/" +
                    server.getAttribute(name, "GranularityPeriod") + "/" + server.getAttribute(name, "Active"));
            server.invoke(name, "start", new Object[0], new String[0]);
            m.start();
            m.setGranularityPeriod(20);
            try {
                boolean done = false;
                for (int n = 0; n < 200 && !done; n++) {
                    Thread.sleep(25);
                    if (i == 0) done = counter.getDerivedGauge(sensor).intValue() == 37;
                    if (i == 1) done = gauge.getDerivedGauge().longValue() == 3;
                    if (i == 2) {
                        try { done = "ready".equals(strings.getDerivedGauge(sensor)); }
                        catch (ClassCastException pending) { /* Initial gauge is Integer zero. */ }
                    }
                }
                System.out.println(m.isActive() + "/" + done);
                if (!done) throw new AssertionError(attributes[i]);
            } finally {
                server.unregisterMBean(name);
            }
            System.out.println(m.isActive());
            m.stop();
        }
        System.out.println(counter.getDerivedGauge() + "/" + gauge.getDerivedGauge(sensor) + "/" +
                strings.getDerivedGauge() + "/" + (counter.getDerivedGaugeTimeStamp(sensor) > 0));
        counter.removeObservedObject(sensor);
        System.out.println(counter.getDerivedGauge(sensor) + "/" + counter.getDerivedGaugeTimeStamp());
    }

    public interface MutableMBean {
        int getCount();
        long getLargeCount();
        String getState();
        int[] getValues();
        Detail getDetail();
        CompositeData getData();
    }

    public static class Detail {
        public int getSize() { return 15; }
        public int getFailed() { throw new IllegalStateException("unavailable"); }
        public Integer getAbsent() { return null; }
    }

    public static class Mutable implements MutableMBean {
        volatile int count = 37;
        volatile String state = "ready";
        private final CompositeData data;

        Mutable() throws OpenDataException {
            String[] keys = {"amount"};
            CompositeType type = new CompositeType("Stats", "Stats", keys, keys,
                    new OpenType<?>[]{SimpleType.INTEGER});
            data = new CompositeDataSupport(type, keys, new Object[]{21});
        }

        public int getCount() { return count; }
        public long getLargeCount() { return Long.MAX_VALUE - 1; }
        public String getState() { return state; }
        public int[] getValues() { return new int[12]; }
        public Detail getDetail() { return new Detail(); }
        public CompositeData getData() { return data; }
    }

    private static class Events implements NotificationListener {
        private volatile MonitorNotification last;
        public void handleNotification(Notification notification, Object handback) {
            last = (MonitorNotification) notification;
        }
        void await(Monitor monitor, long sequence) throws Exception {
            for (int i = 0; i < 200; i++) {
                MonitorNotification n = last;
                if (n != null && n.getSequenceNumber() >= sequence) {
                    if (n.getSequenceNumber() != sequence || n.getSource() != monitor)
                        throw new AssertionError(n);
                    System.out.println(sequence + "/" + n.getType() + "/" + n.getObservedObject()
                            + "/" + n.getObservedAttribute() + "/" + n.getDerivedGauge()
                            + "/" + n.getTrigger() + "/" + n.getMessage());
                    return;
                }
                Thread.sleep(20);
            }
            throw new AssertionError(monitor.getObservedAttribute() + "/" + sequence);
        }
    }

    private static void alarms() throws Exception {
        MBeanServer server = MBeanServerFactory.newMBeanServer();
        ObjectName sensor = new ObjectName("beans:type=Mutable");
        ObjectName name = new ObjectName("beans:type=Alarm");
        Mutable bean = new Mutable();
        server.registerMBean(bean, sensor);
        // Three increments from 1 reach Long.MAX_VALUE exactly. The next
        // threshold is representable even though the sampled value plus
        // one increment would overflow a signed long.
        CounterMonitor large = new CounterMonitor();
        large.setInitThreshold(1L);
        large.setOffset(Long.MAX_VALUE / 3);
        large.setNotify(true);
        large.setObservedAttribute("LargeCount");
        large.addObservedObject(sensor);
        large.setGranularityPeriod(20);
        Events crossings = new Events();
        large.addNotificationListener(crossings, null, null);
        server.registerMBean(large, name);
        try {
            large.start();
            crossings.await(large, 0);
            if (large.getThreshold(sensor).longValue() != Long.MAX_VALUE)
                throw new AssertionError(large.getThreshold(sensor));
            System.out.println(large.getThreshold(sensor));
        } finally {
            large.stop();
            server.unregisterMBean(name);
        }
        CounterMonitor counter = new CounterMonitor();
        counter.setInitThreshold(10);
        counter.setOffset(5);
        counter.setNotify(true);
        GaugeMonitor gauge = new GaugeMonitor();
        gauge.setNotifyHigh(true);
        gauge.setNotifyLow(true);
        gauge.setThresholds(8, 3);
        StringMonitor strings = new StringMonitor();
        strings.setStringToCompare("ready");
        strings.setNotifyMatch(true);
        strings.setNotifyDiffer(true);
        for (Monitor m : new Monitor[]{counter, gauge, strings}) {
            Events listener = new Events();
            m.addNotificationListener(listener, null, null);
            m.addObservedObject(sensor);
            m.setGranularityPeriod(20);
            m.setObservedAttribute(m == strings ? "State" : "Count");
            server.registerMBean(m, name);
            try {
                m.start();
                listener.await(m, 0);
                if (m == counter) {
                    System.out.println(counter.getThreshold(sensor));
                    bean.count = 40;
                    listener.await(m, 1);
                    System.out.println(counter.getThreshold(sensor));
                } else if (m == gauge) {
                    bean.count = 2;
                    listener.await(m, 1);
                    m.setObservedAttribute("Values.length");
                    listener.await(m, 2);
                    m.setObservedAttribute("Data.missing");
                    listener.await(m, 3);
                    m.setObservedAttribute("Data.amount");
                    listener.await(m, 4);
                    m.setObservedAttribute("State");
                    listener.await(m, 5);
                    m.setObservedAttribute("Detail.size");
                    listener.await(m, 6);
                    gauge.setThresholds(8L, 3L);
                    listener.await(m, 7);
                    gauge.setThresholds(8, 3);
                    listener.await(m, 8);
                    m.setObservedAttribute("Detail.failed");
                    listener.await(m, 9);
                    m.setObservedAttribute("Detail.absent");
                    listener.await(m, 10);
                } else {
                    bean.state = "busy";
                    listener.await(m, 1);
                    bean.state = "ready";
                    listener.await(m, 2);
                }
            } finally {
                m.stop();
                server.unregisterMBean(name);
            }
        }
    }

    public static void main(String[] args) throws Exception {
        ObjectName a = new ObjectName("beans:type=A");
        ObjectName b = new ObjectName("beans:type=B");
        CounterMonitor counter = new CounterMonitor();
        MonitorMBean monitor = counter;
        System.out.println(monitor.getGranularityPeriod() + "/" + monitor.getObservedObject());
        counter.setInitThreshold(100L);
        counter.setOffset(2L);
        counter.setModulus(1000L);
        counter.setDifferenceMode(true);
        counter.setNotify(true);
        monitor.setObservedAttribute("Count");
        monitor.setGranularityPeriod(50);
        monitor.addObservedObject(a);
        monitor.addObservedObject(b);
        monitor.addObservedObject(new ObjectName("beans:type=A"));
        monitor.getObservedObjects()[0] = null;
        System.out.println(Arrays.toString(monitor.getObservedObjects()));
        System.out.println(monitor.getGranularityPeriod() + "/" + monitor.getObservedAttribute());
        System.out.println(counter.getThreshold() + "/" + counter.getThreshold(b) + "/" +
                counter.getOffset() + "/" + counter.getModulus() + "/" + counter.getDifferenceMode() +
                "/" + counter.getNotify());
        monitor.removeObservedObject(a);
        System.out.println(monitor.getObservedObject() + "/" + counter.getThreshold(a));
        monitor.setObservedObject(a);
        System.out.println(monitor.containsObservedObject(b) + "/" + monitor.getObservedObjects().length);
        GaugeMonitor gauge = new GaugeMonitor();
        gauge.setThresholds(4.5, -1.5);
        gauge.setNotifyHigh(true);
        gauge.setNotifyLow(false);
        System.out.println(gauge.getHighThreshold() + "/" + gauge.getLowThreshold() + "/" +
                gauge.getNotifyHigh() + "/" + gauge.getNotifyLow());
        StringMonitor strings = new StringMonitor();
        System.out.println("default=" + strings.getStringToCompare());
        strings.setStringToCompare("ready");
        strings.setNotifyMatch(true);
        System.out.println(strings.getStringToCompare() + "/" + strings.getNotifyMatch() + "/" +
                strings.getNotifyDiffer());
        for (Monitor m : new Monitor[]{counter, gauge, strings}) {
            MBeanNotificationInfo n = m.getNotificationInfo()[0];
            System.out.println(n.getName() + "/" + n.getDescription() + "/" + Arrays.toString(n.getNotifTypes()));
        }
        try { monitor.setGranularityPeriod(0); } catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        try { counter.setOffset(-1); } catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        try { gauge.setThresholds(1, 2); } catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        try { gauge.setThresholds(1L, 2); } catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        try { strings.setStringToCompare(null); } catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        System.out.println(new MonitorSettingException("bad").getMessage());
        sample();
        alarms();
    }
}
