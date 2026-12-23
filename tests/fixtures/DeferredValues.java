import jakarta.el.ELContext;
import jakarta.el.ELResolver;

public class DeferredValues extends ELResolver {
    private final String[] rows = {"first", "second"};

    public Object getValue(ELContext context, Object base, Object key) {
        if (base == null && "paramValues".equals(key)) {
            context.setPropertyResolved(true);
            return null; // The container should already have resolved this implicit name.
        }
        if (base == null && "source".equals(key)) {
            context.setPropertyResolved(true);
            return rows;
        }
        if (base == null && "words".equals(key)) {
            context.setPropertyResolved(true);
            return "red,green,blue";
        }
        if (base == rows && Integer.valueOf(1).equals(key)) {
            context.setPropertyResolved(true);
            return "intercepted";
        }
        return null;
    }

    public Class<?> getType(ELContext context, Object base, Object key) { return null; }
    public boolean isReadOnly(ELContext context, Object base, Object key) { return false; }
    public void setValue(ELContext context, Object base, Object key, Object value) {}
    public Class<?> getCommonPropertyType(ELContext context, Object base) { return null; }
}
