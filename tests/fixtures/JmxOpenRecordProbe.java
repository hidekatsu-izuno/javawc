import javax.management.openmbean.*;

public class JmxOpenRecordProbe {
    public record Row(String name, String getValue) {
        public String getName() { return name; }
    }

    public static void main(String[] args) throws Throwable {
        String[] keys = {"name", "getValue"};
        CompositeType type = new CompositeType("Row", "Row", keys, keys,
                new OpenType<?>[]{SimpleType.STRING, SimpleType.STRING});
        CompositeData data = new CompositeDataSupport(type, keys, new Object[]{"A", "B"});
        CompositeDataInvocationHandler handler = new CompositeDataInvocationHandler(data);
        for (String method : new String[]{"name", "getValue", "getName"}) {
            try {
                System.out.println(handler.invoke(null, Row.class.getMethod(method), null));
            } catch (IllegalArgumentException e) {
                System.out.println(e.getMessage());
            }
        }
    }
}
