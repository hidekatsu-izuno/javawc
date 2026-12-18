import javax.management.*;

public class JmxWrapperProbe {
    public interface Gauge {
        int getValue();
        void setValue(int v);
        int plus(int delta);
    }
    public interface ReadingMBean { String getPrivateNote(); }
    public static class Reading implements Gauge, ReadingMBean {
        private int value;
        public Reading() {}
        public String getPrivateNote() { return "hidden"; }
        public int getValue() { return value; }
        public void setValue(int v) { value = v; }
        public int plus(int delta) { return value + delta; }
    }

    public static class Self extends StandardMBean implements Gauge {
        private int value;
        public Self() throws NotCompliantMBeanException { super(Gauge.class); }
        public int getValue() { return value; }
        public void setValue(int v) { value = v; }
        public int plus(int delta) { return value + delta; }
        int impact(MBeanOperationInfo info) { return getImpact(info); }
        protected String getDescription(MBeanInfo info) { return "custom"; }
        protected String getDescription(MBeanAttributeInfo info) { return "reading"; }
    }

    public static void main(String[] args) throws Exception {
        Reading first = new Reading();
        StandardMBean wrapper = new StandardMBean(first, Gauge.class);
        System.out.println(wrapper.getImplementation() == first);
        System.out.println(wrapper.getImplementationClass() == Reading.class);
        System.out.println(wrapper.getMBeanInterface() == Gauge.class);
        MBeanInfo info = wrapper.getMBeanInfo();
        System.out.println(info.getClassName() + ":" + info.getConstructors().length);
        System.out.println(info.getDescriptor().getFieldValue("interfaceClassName"));
        System.out.println(info.getDescriptor().getFieldValue("mxbean"));
        System.out.println(wrapper.getMBeanInfo() == info);
        wrapper.setAttribute(new Attribute("Value", 5));
        System.out.println(wrapper.getAttribute("Value"));
        System.out.println(wrapper.getAttributes(new String[]{"PrivateNote", "Value"}).size());
        try { wrapper.getAttribute("PrivateNote"); }
        catch (AttributeNotFoundException e) { System.out.println("private"); }
        System.out.println(wrapper.invoke("plus", new Object[]{7}, new String[]{"int"}));
        Reading second = new Reading();
        wrapper.setImplementation(second);
        try { wrapper.setImplementation("wrong"); }
        catch (NotCompliantMBeanException e) { System.out.println("incompatible"); }
        System.out.println(wrapper.getImplementation() == second);
        System.out.println(wrapper.getAttribute("Value"));
        StandardMBean inferred = new StandardMBean(first, null);
        System.out.println(inferred.getMBeanInterface() == ReadingMBean.class);
        System.out.println(inferred.getAttribute("PrivateNote"));
        Self self = new Self();
        System.out.println(self.impact(null) == MBeanOperationInfo.UNKNOWN);
        MBeanOperationInfo action = new MBeanOperationInfo("reset", "reset", null, "void",
                MBeanOperationInfo.ACTION);
        System.out.println(self.impact(action) == MBeanOperationInfo.ACTION);
        self.setAttribute(new Attribute("Value", 4));
        System.out.println(self.getImplementation() == self);
        System.out.println(self.getMBeanInfo().getDescription() + ":" + self.getValue());
        System.out.println(self.getMBeanInfo().getAttributes()[0].getDescription());

        MBeanNotificationInfo event = new MBeanNotificationInfo(new String[]{"reading"},
                Notification.class.getName(), "reading changed");
        NotificationBroadcasterSupport support = new NotificationBroadcasterSupport(event);
        StandardEmitterMBean emitter = new StandardEmitterMBean(second, Gauge.class, support);
        StandardEmitterMBean nested = new StandardEmitterMBean(second, Gauge.class, emitter);
        try {
            nested.sendNotification(new Notification("reading", nested, 0));
            throw new AssertionError("unexpected forwarding through nested emitter");
        } catch (ClassCastException expected) {
            System.out.println(expected.getMessage());
        }
        emitter.getNotificationInfo()[0] = null;
        System.out.println(emitter.getMBeanInfo().getNotifications()[0].getDescription());
        MBeanServer server = MBeanServerFactory.newMBeanServer();
        ObjectName name = new ObjectName("probe:type=Wrapper");
        server.registerMBean(emitter, name);
        server.setAttribute(name, new Attribute("Value", 9));
        System.out.println(server.getAttribute(name, "Value"));
        NotificationListener listener = (n, h) -> System.out.println(n.getType() + ":" + h);
        server.addNotificationListener(name, listener, null, "user");
        emitter.sendNotification(new Notification("reading", emitter, 1));
        server.removeNotificationListener(name, listener);
        emitter.sendNotification(new Notification("reading", emitter, 2));
        server.unregisterMBean(name);
        try { new StandardEmitterMBean(first, Gauge.class, null); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
    }
}
