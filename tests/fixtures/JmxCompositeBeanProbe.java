import java.beans.ConstructorProperties;
import java.lang.reflect.Proxy;
import java.util.List;
import javax.management.openmbean.*;

public class JmxCompositeBeanProbe {
    public static class Base {
        protected int value = 19;
        public int getValue() { return value; }
        public void setValue(int value) {
            if (value < 0) throw new IllegalArgumentException("negative");
            this.value = value;
        }
    }
    public static class Named extends Base {
        @ConstructorProperties("value")
        public Named(int value) { this.value = value + 1; }
    }
    public static class Mutable extends Base {
        private String name = "default";
        private boolean active;
        private List<Named> items;
        public String getName() { return name; }
        public void setName(String name) { this.name = name + ":" + active; }
        public boolean isActive() { return active; }
        public void setActive(boolean active) { this.active = active; }
        public List<Named> getItems() { return items; }
        public void setItems(List<Named> items) { this.items = items; }
    }
    public static class Group {
        private final List<Named> items;
        @ConstructorProperties("items")
        public Group(List<Named> items) { this.items = items; }
        public List<Named> getItems() { return items; }
    }
    public interface View {
        Named getNamed();
        Mutable getBean();
        Mutable getPartial();
        Mutable getFailure();
        Group getGroup();
    }
    private static CompositeType type(String[] keys, OpenType<?>... types) throws Exception {
        return new CompositeType("test", "test", keys, keys, types);
    }
    public static void main(String[] args) throws Throwable {
        String[] value = {"value"};
        CompositeType one = type(value, SimpleType.INTEGER);
        CompositeData item = new CompositeDataSupport(one, value, new Object[]{5});
        CompositeData bad = new CompositeDataSupport(one, value, new Object[]{-1});
        String[] fields = {"value", "name", "items", "active"};
        CompositeType full = type(fields, SimpleType.INTEGER, SimpleType.STRING,
                new ArrayType<>(1, one), SimpleType.BOOLEAN);
        CompositeData bean = new CompositeDataSupport(full, fields,
                new Object[]{12, "sample", new CompositeData[]{item, null}, true});
        String[] keys = {"bean", "named", "partial", "failure", "group"};
        CompositeData data = new CompositeDataSupport(type(keys, full, one, one, one, full),
                keys, new Object[]{bean, item, item, bad, bean});
        CompositeDataInvocationHandler handler = new CompositeDataInvocationHandler(data);
        View view = (View)Proxy.newProxyInstance(View.class.getClassLoader(), new Class<?>[]{View.class}, handler);
        System.out.println(view.getNamed().getValue());
        Mutable result = view.getBean();
        System.out.println(result.getName() + "/" + result.getValue() + "/" + result.getItems().get(0).getValue());
        System.out.println(view.getPartial().getName() + "/" + view.getPartial().getValue());
        List<Named> group = view.getGroup().getItems();
        System.out.println(group.get(0).getValue() + "/" + (group.get(1) == null));
        try {
            handler.invoke(view, View.class.getMethod("getFailure"), null);
            throw new AssertionError();
        } catch (java.io.InvalidObjectException e) {
            for (Throwable t = e; t != null; t = t.getCause())
                System.out.println(t.getClass().getName() + "/" + t.getMessage());
        }
    }
}
