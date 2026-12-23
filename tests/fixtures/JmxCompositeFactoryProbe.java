import java.util.List;
import javax.management.openmbean.*;

public class JmxCompositeFactoryProbe {
    public static final class Reading {
        static int calls;
        final int level;
        private Reading(int level) { this.level = level; }
        public int getLevel() { return level; }
        public static Reading from(CompositeData data) {
            calls++;
            int value = (Integer) data.get("level");
            if (value < 0) throw new IllegalArgumentException("negative");
            return new Reading(value);
        }
        public static Reading from(String data) { throw new AssertionError(); }
    }
    public static class Base {
        public static Inherited from(CompositeData data) {
            return new Inherited((Integer) data.get("level") + 1);
        }
    }
    public static class Inherited extends Base {
        private final int level;
        Inherited(int level) { this.level = level; }
        public int getLevel() { return level; }
    }
    public static class Hidden extends Inherited {
        Hidden(int level) { super(level); }
        public static Hidden from(CompositeData data) {
            return new Hidden((Integer) data.get("level") + 2);
        }
    }
    public static class NonStatic {
        public int getLevel() { return 0; }
        public NonStatic from(CompositeData data) { return this; }
    }
    public static class WrongType {
        public int getLevel() { return 0; }
        public static String from(CompositeData data) { return "bad"; }
    }
    public interface View {
        Reading getItem();
        Inherited getInherited();
        Hidden getHidden();
        Reading getAbsent();
        Reading getFailure();
        List<Reading> getHistory();
        Reading[] getSamples();
        NonStatic getNonStatic();
        WrongType getWrongType();
    }
    public static void main(String[] args) throws Throwable {
        String[] key = {"level"};
        CompositeType item = new CompositeType("reading", "reading", key, key,
                new OpenType<?>[]{SimpleType.INTEGER});
        CompositeData good = new CompositeDataSupport(item, key, new Object[]{17});
        CompositeData bad = new CompositeDataSupport(item, key, new Object[]{-1});
        String[] names = {"item", "absent", "failure", "history", "samples", "nonStatic", "wrongType", "inherited", "hidden"};
        ArrayType<?> array = new ArrayType<>(1, item);
        CompositeType type = new CompositeType("view", "view", names, names,
                new OpenType<?>[]{item, item, item, array, array, item, item, item, item});
        CompositeData[] values = {good, null, good};
        CompositeData data = new CompositeDataSupport(type, names,
                new Object[]{good, null, bad, values, values, good, good, good, good});
        CompositeDataInvocationHandler handler = new CompositeDataInvocationHandler(data);
        View view = (View) java.lang.reflect.Proxy.newProxyInstance(View.class.getClassLoader(),
                new Class<?>[]{View.class}, handler);
        System.out.println(view.getItem().getLevel() + "/" + (view.getAbsent() == null));
        System.out.println(view.getInherited().getLevel() + "/" + view.getHidden().getLevel());
        List<Reading> history = view.getHistory();
        Reading[] samples = view.getSamples();
        System.out.println(history.get(2).getLevel() + "/" + (history.get(1) == null)
                + "/" + samples[0].getLevel() + "/" + (samples[1] == null));
        for (String name : new String[]{"getFailure", "getNonStatic", "getWrongType"}) {
            try {
                handler.invoke(view, View.class.getMethod(name), null);
                throw new AssertionError(name);
            } catch (java.io.InvalidObjectException e) {
                for (Throwable t = e; t != null; t = t.getCause())
                    System.out.println(t.getClass().getName() + "/" + t.getMessage());
            }
        }
        System.out.println("calls " + Reading.calls);
    }
}
