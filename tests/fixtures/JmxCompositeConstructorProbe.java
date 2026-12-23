import java.beans.ConstructorProperties;
import java.lang.reflect.Proxy;
import javax.management.ConstructorParameters;
import javax.management.openmbean.*;

public class JmxCompositeConstructorProbe {
    public static class Metric {
        private final String label;
        private final int value;
        @ConstructorProperties("value")
        public Metric(int value) { this("fallback", value); }
        @ConstructorParameters({"label", "value"})
        @ConstructorProperties({"ignored", "names"})
        public Metric(String label, int value) {
            if (value < 0) throw new IllegalArgumentException("negative");
            this.label = label;
            this.value = value;
        }
        public int getValue() { return value; }
        public String getLabel() { return label; }
    }
    public record Snapshot(long timestamp, String name, boolean active) {}
    public static class Ambiguous {
        @ConstructorParameters("label") public Ambiguous(String label) {}
        @ConstructorParameters("value") public Ambiguous(int value) {}
        public String getLabel() { return ""; }
        public int getValue() { return 0; }
    }
    public static class Unknown {
        @ConstructorParameters("Value") public Unknown(int value) {}
        public int getValue() { return 0; }
    }
    public static class Repeated {
        @ConstructorParameters({"value", "value"}) public Repeated(int a, int b) {}
        public int getValue() { return 0; }
    }
    public static class Mismatch {
        @ConstructorParameters("value") public Mismatch(long value) {}
        public int getValue() { return 0; }
    }
    public static class Count {
        @ConstructorProperties("value") public Count(int a, int b) {}
        public int getValue() { return 0; }
    }
    public interface View {
        Unknown getUnknown();
        Repeated getRepeated();
        Mismatch getMismatch();
        Count getCount();
        Ambiguous getAmbiguous();
        Metric getMetric();
        Metric getMinimal();
        Snapshot getRecord();
        Metric getFailure();
        Metric getMissing();
    }
    private static CompositeType type(String[] keys, OpenType<?>... types) throws Exception {
        return new CompositeType("test", "test", keys, keys, types);
    }
    public static void main(String[] args) throws Throwable {
        String[] fields = {"value", "label"};
        String[] keys = {"metric", "minimal", "record", "failure", "missing", "ambiguous", "unknown", "repeated", "mismatch", "count"};
        String[] components = {"active", "name", "timestamp"};
        CompositeType item = type(fields, SimpleType.INTEGER, SimpleType.STRING);
        CompositeType minimal = type(new String[]{"value"}, SimpleType.INTEGER);
        CompositeType missing = type(new String[]{"label"}, SimpleType.STRING);
        CompositeType record = type(components, SimpleType.BOOLEAN, SimpleType.STRING, SimpleType.LONG);
        CompositeData valid = new CompositeDataSupport(item, fields, new Object[]{3, "three"});
        CompositeData data = new CompositeDataSupport(type(keys, item, minimal, record, item, missing, item, item, item, item, item),
                keys, new Object[]{
                    new CompositeDataSupport(item, fields, new Object[]{13, "full"}),
                    new CompositeDataSupport(minimal, new String[]{"value"}, new Object[]{21}),
                    new CompositeDataSupport(record, components, new Object[]{true, "current", 4200000000L}),
                    new CompositeDataSupport(item, fields, new Object[]{-1, "bad"}),
                    new CompositeDataSupport(missing, new String[]{"label"}, new Object[]{"missing"}),
                    valid, valid, valid, valid, valid
                });
        CompositeDataInvocationHandler handler = new CompositeDataInvocationHandler(data);
        View view = (View) Proxy.newProxyInstance(View.class.getClassLoader(), new Class<?>[]{View.class}, handler);
        Metric metric = view.getMetric();
        Metric small = view.getMinimal();
        Snapshot snapshot = view.getRecord();
        System.out.println(metric.getLabel() + "/" + metric.getValue());
        System.out.println(small.getLabel() + "/" + small.getValue());
        System.out.println(snapshot.name() + "/" + snapshot.timestamp() + "/" + snapshot.active());
        for (String name : new String[]{"getFailure", "getMissing", "getAmbiguous",
                "getUnknown", "getRepeated", "getMismatch", "getCount"}) {
            try {
                handler.invoke(view, View.class.getMethod(name), null);
                throw new AssertionError(name);
            } catch (java.io.InvalidObjectException e) {
                for (Throwable t = e; t != null; t = t.getCause())
                    System.out.println(t.getClass().getName() + "/" + t.getMessage());
            }
        }
    }
}
