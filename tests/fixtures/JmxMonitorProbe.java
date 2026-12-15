import java.util.Arrays;
import javax.management.*;
import javax.management.monitor.*;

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
    }
}
