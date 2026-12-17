import java.lang.reflect.Proxy;
import javax.management.*;
import javax.management.openmbean.*;

public class JmxClientProbe {
    public interface Readable {
        String getName();
        int getCount();
        boolean isActive();
        String getMissing();
        String invalid();
    }

    public interface CounterMBean {
        int getCount();
        void setCount(int count);
        boolean isReady();
        int plus(int delta);
    }
    public static class Counter extends NotificationBroadcasterSupport implements CounterMBean {
        private int count;
        @ConstructorParameters({"count"})
        public Counter(int count) { this.count = count; }
        public int getCount() { return count; }
        public void setCount(int value) { count = value; }
        public boolean isReady() { return count > 0; }
        public int plus(int delta) { return count + delta; }
    }
    public @interface Label {
        @DescriptorKey("label") String value();
    }
    @MXBean public interface Flagged {}
    @MXBean(false) public interface HiddenMXBean {}
    public interface NormalMXBean {}
    interface PrivateMXBean {}

    private static Readable proxy(CompositeData data) {
        CompositeDataInvocationHandler handler = new CompositeDataInvocationHandler(data);
        System.out.println(handler.getCompositeData() == data);
        return (Readable) Proxy.newProxyInstance(Readable.class.getClassLoader(),
                new Class<?>[] {Readable.class}, handler);
    }

    public static void main(String[] args) throws Exception {
        System.out.println(JMX.isMXBeanInterface(Flagged.class));
        System.out.println(JMX.isMXBeanInterface(HiddenMXBean.class));
        System.out.println(JMX.isMXBeanInterface(NormalMXBean.class));
        System.out.println(JMX.isMXBeanInterface(PrivateMXBean.class));
        System.out.println(JMX.isMXBeanInterface(Counter.class));
        System.out.println(Label.class.getMethod("value").getAnnotation(DescriptorKey.class).value());
        System.out.println(Counter.class.getConstructor(int.class)
                .getAnnotation(ConstructorParameters.class).value()[0]);
        System.out.println(JMX.class.getField("MXBEAN_FIELD").get(null));

        String[] keys = {"Name", "count", "active"};
        CompositeType type = new CompositeType("T", "T", keys, keys,
                new OpenType<?>[]{SimpleType.STRING, SimpleType.INTEGER, SimpleType.BOOLEAN});
        CompositeData data = new CompositeDataSupport(type, keys, new Object[]{"item", 7, true});
        Readable item = proxy(data);
        System.out.println(item.getName() + ":" + item.getCount() + ":" + item.isActive());
        System.out.println(item.equals(proxy(data)));
        System.out.println(item.hashCode() == data.hashCode() + 0x43444948);
        System.out.println(item.toString().startsWith("Proxy["));
        try { item.invalid(); } catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        try { item.getMissing(); } catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        try { new CompositeDataInvocationHandler(null); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }

        MBeanServer server = MBeanServerFactory.newMBeanServer();
        ObjectName name = new ObjectName("test:type=Counter");
        server.registerMBean(new Counter(4), name);
        CounterMBean bean = JMX.newMBeanProxy(server, name, CounterMBean.class);
        System.out.println(bean.getCount());
        bean.setCount(9);
        System.out.println(bean.getCount() + ":" + bean.isReady() + ":" + bean.plus(3));
        MBeanServerInvocationHandler handler = (MBeanServerInvocationHandler) Proxy.getInvocationHandler(bean);
        System.out.println(handler.getMBeanServerConnection() == server);
        System.out.println(handler.getObjectName().equals(name) + ":" + handler.isMXBean());
        System.out.println(bean.equals(MBeanServerInvocationHandler.newProxyInstance(server, name,
                CounterMBean.class, false)));
        CounterMBean mx = JMX.newMXBeanProxy(server, name, CounterMBean.class, true);
        System.out.println(((MBeanServerInvocationHandler) Proxy.getInvocationHandler(mx)).isMXBean());
        System.out.println(((NotificationEmitter) mx).getNotificationInfo().length);
        server.unregisterMBean(name);
    }
}
