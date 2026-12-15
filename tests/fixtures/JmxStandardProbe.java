import java.io.IOException;
import java.util.*;
import javax.management.*;
import javax.management.timer.Timer;

public class JmxStandardProbe {
    public interface Base { int getCount(); }
    public interface CounterMBean extends Base {
        void setCount(int v);
        boolean isReady();
        String echo(String s);
        long echo(long n);
        void reset();
        void fail() throws IOException;
        void crash();
    }
    public static class Counter extends NotificationBroadcasterSupport implements CounterMBean {
        private int count;
        public int getCount() { return count; }
        public void setCount(int n) { count = n; }
        public boolean isReady() { return true; }
        public String echo(String s) { return "value=" + s; }
        public long echo(long n) { return n + count; }
        public void reset() {
            count = 0;
            sendNotification(new Notification("reset", this, 1));
        }
        public void fail() throws IOException { throw new IOException("checked"); }
        public void crash() { throw new IllegalArgumentException("runtime"); }
        public int getHidden() { return 42; }
    }
    public static class Child extends Counter {
        public Child() {}
        public Child(int value, String[][] names, long[] values) {
            throw new AssertionError();
        }
        private Child(String hidden) {}
    }
    public static class Changing extends Counter {
        public MBeanNotificationInfo[] getNotificationInfo() {
            return new MBeanNotificationInfo[0];
        }
    }
    static void descriptor(MBeanInfo info) {
        Descriptor d = info.getDescriptor();
        for (String key : d.getFieldNames()) {
            String value = (String) d.getFieldValue(key);
            System.out.println(key + "=" + value);
        }
    }
    static void constructors(MBeanInfo info) {
        descriptor(info);
        TreeSet<String> signatures = new TreeSet<>();
        for (MBeanConstructorInfo ctor : info.getConstructors()) {
            String text = ctor.getName() + "/" + ctor.getDescription();
            for (MBeanParameterInfo p : ctor.getSignature())
                text += "/" + p.getName() + "/" + p.getType();
            signatures.add(text);
        }
        for (String line : signatures) System.out.println(line);
    }
    public interface BrokenMBean {
        String getText();
        void setText(int n);
    }
    public static class Broken implements BrokenMBean {
        public String getText() { return ""; }
        public void setText(int n) {}
    }

    static void invalid(MBeanServer server, ObjectName name, int i) throws Exception {
        try {
            switch (i) {
                case 0: server.getAttribute(name, "Hidden"); break;
                case 1: server.setAttribute(name, new Attribute("Ready", false)); break;
                case 2: server.setAttribute(name, new Attribute("Count", "bad")); break;
                case 3: server.invoke(name, "echo", null, null); break;
                case 4: server.invoke(name, "fail", null, null); break;
                case 5: server.invoke(name, "crash", null, null); break;
                case 6: server.registerMBean(new Broken(), new ObjectName("app:type=Bad")); break;
            }
            throw new AssertionError(i);
        } catch (Exception e) {
            System.out.println(e.getClass().getName() + "/" +
                    (e.getCause() == null ? "-" : e.getCause().getClass().getName()));
        }
    }
    public static void main(String[] args) throws Exception {
        MBeanServer s = MBeanServerFactory.newMBeanServer();
        ObjectName name = new ObjectName("app:type=Child");
        Child child = new Child();
        System.out.println(s.registerMBean(child, name).getClassName());
        MBeanInfo info = s.getMBeanInfo(name);
        System.out.println(info.getClassName() + "/" + info.getDescription());
        constructors(info);
        MBeanParameterInfo param = new MBeanParameterInfo("p", "int", "value");
        MBeanParameterInfo[] params = {param};
        MBeanConstructorInfo ctor = new MBeanConstructorInfo("Child", "new", params);
        params[0] = null;
        ctor.getSignature()[0] = null;
        MBeanConstructorInfo copy = (MBeanConstructorInfo) ctor.clone();
        System.out.println(copy != ctor && copy.getSignature()[0] == param);
        System.out.println(new MBeanConstructorInfo("Child", "new", null).getSignature().length);
        TreeSet<String> entries = new TreeSet<>();
        for (MBeanAttributeInfo a : info.getAttributes())
            entries.add(a.getName() + "/" + a.getType() + "/" + a.isReadable() + "/" + a.isWritable() + "/" + a.isIs());
        for (MBeanOperationInfo op : info.getOperations()) {
            String text = op.getName() + "/" + op.getReturnType() + "/" + op.getImpact();
            for (MBeanParameterInfo p : op.getSignature()) text += "/" + p.getName() + "/" + p.getType();
            entries.add(text);
        }
        for (String line : entries) System.out.println(line);
        s.setAttribute(name, new Attribute("Count", 3));
        System.out.println(s.getAttribute(name, "Ready") + "/" + s.getAttribute(name, "Count"));
        System.out.println(s.invoke(name, "echo", new Object[]{4}, new String[]{"long"}));
        System.out.println(s.invoke(name, "echo", new Object[]{"ok"}, new String[]{"java.lang.String"}));
        AttributeList updates = new AttributeList();
        updates.add(new Attribute("Count", 9));
        updates.add(new Attribute("Hidden", 0));
        System.out.println(s.setAttributes(name, updates));
        System.out.println(s.getAttributes(name, new String[]{"Ready", "Missing", "Count"}));
        s.addNotificationListener(name, (note, h) -> System.out.println(note.getType() + "/" + note.getSource().equals(name)), null, null);
        System.out.println(s.invoke(name, "reset", null, null));
        System.out.println(child.getCount());
        for (int i=0; i<7; i++) invalid(s, name, i);
        s.unregisterMBean(name);
        s.registerMBean(new Changing(), name);
        descriptor(s.getMBeanInfo(name));
        s.unregisterMBean(name);
        Timer timer = new Timer();
        s.registerMBean(timer, name);
        constructors(s.getMBeanInfo(name));
        s.setAttribute(name, new Attribute("SendPastNotifications", true));
        System.out.println(timer.getSendPastNotifications() + "/" + s.getAttribute(name, "Active"));
        s.invoke(name, "start", null, null);
        System.out.println(timer.isActive());
        s.unregisterMBean(name);
        System.out.println(timer.isActive());
    }
}
