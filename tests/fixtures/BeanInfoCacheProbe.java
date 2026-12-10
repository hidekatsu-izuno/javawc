import java.beans.BeanInfo;
import java.beans.IntrospectionException;
import java.beans.Introspector;
import java.beans.PropertyDescriptor;

public final class BeanInfoCacheProbe {
    public static class First {
        public String getName() { return "name"; }
        public void setName(String value) {}
    }

    public static class Second {
        public int getCount() { return 7; }
    }

    static final class EqualGroup extends ThreadGroup {
        EqualGroup(String name) { super(name); }
        public boolean equals(Object other) { return other instanceof EqualGroup; }
        public int hashCode() { return 2; }
    }

    private static BeanInfo info(Class<?> type) {
        try { return Introspector.getBeanInfo(type); }
        catch (IntrospectionException e) { throw new AssertionError(e); }
    }

    private static PropertyDescriptor property(BeanInfo info, String name) {
        for (PropertyDescriptor property : info.getPropertyDescriptors()) {
            if (property.getName().equals(name)) return property;
        }
        throw new AssertionError(name);
    }

    public static void main(String[] args) throws Exception {
        Introspector.flushCaches();
        BeanInfo first = info(First.class);
        BeanInfo second = info(Second.class);
        System.out.println("identity:" + (first == info(First.class)) + ":" + (second == info(Second.class)));
        property(first, "name").setDisplayName("changed");
        System.out.println("cached edit:" + property(info(First.class), "name").getDisplayName());

        BeanInfo[] fromThreads = new BeanInfo[4];
        Thread sameGroup = new Thread(() -> fromThreads[0] = info(First.class));
        sameGroup.start();
        sameGroup.join();
        ThreadGroup firstGroup = new EqualGroup("other");
        Thread otherGroup = new Thread(firstGroup, () -> {
            fromThreads[1] = info(First.class);
            Introspector.flushFromCaches(First.class);
            fromThreads[2] = info(First.class);
        });
        otherGroup.start();
        otherGroup.join();
        Thread otherEqualGroup = new Thread(new EqualGroup("same"), () -> fromThreads[3] = info(First.class));
        otherEqualGroup.start();
        otherEqualGroup.join();
        System.out.println("thread groups:" + (first == fromThreads[0]) + ":" +
            (first == fromThreads[1]) + ":" + (fromThreads[1] == fromThreads[2]) + ":" +
            (fromThreads[2] == fromThreads[3]) + ":" + (first == info(First.class)));

        Introspector.flushFromCaches(First.class);
        BeanInfo reloaded = info(First.class);
        System.out.println("remove one:" + (reloaded == first) + ":" +
            (second == info(Second.class)) + ":" + property(reloaded, "name").getDisplayName());
        Introspector.flushCaches();
        System.out.println("remove all:" + (reloaded == info(First.class)) + ":" + (second == info(Second.class)));
        try { Introspector.flushFromCaches(null); }
        catch (NullPointerException e) { System.out.println("null class"); }
    }
}
