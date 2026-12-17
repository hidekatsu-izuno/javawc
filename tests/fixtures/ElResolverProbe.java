import jakarta.el.*;
import java.util.*;

public class ElResolverProbe {
    static class Context extends ELContext {
        final CompositeELResolver resolver = new CompositeELResolver();
        public ELResolver getELResolver() { return resolver; }
        public FunctionMapper getFunctionMapper() { return null; }
        public VariableMapper getVariableMapper() { return null; }
    }
    static class Labels extends ListResourceBundle {
        protected Object[][] getContents() { return new Object[][] {{"n", 7}}; }
    }
    static class Last extends ELResolver {
        int calls;
        public Object getValue(ELContext c, Object base, Object property) {
            calls++;
            if ("handled".equals(property)) c.setPropertyResolved(true);
            return "last";
        }
        public Class<?> getCommonPropertyType(ELContext c, Object base) { return String.class; }
        public Class<?> getType(ELContext c, Object base, Object key) { return null; }
        public boolean isReadOnly(ELContext c, Object base, Object key) { return true; }
        public void setValue(ELContext c, Object base, Object key, Object value) {}
    }
    public static void main(String[] args) {
        Context c = new Context();
        ELContextListener listener = event -> System.out.println(event.getELContext() == c);
        listener.contextCreated(new ELContextEvent(c));
        CompositeELResolver chain = c.resolver;
        Last last = new Last();
        chain.add(new MapELResolver());
        chain.add(new ResourceBundleELResolver());
        chain.add(last);
        Map<Object,Object> map = new HashMap<>();
        chain.setValue(c, map, 5, "number");
        System.out.println(chain.getValue(c, map, 5) + ":" + chain.getValue(c, map, "5")
                + ":" + c.isPropertyResolved() + ":" + last.calls);
        System.out.println(chain.getValue(c, null, "handled") + ":" + c.isPropertyResolved());
        System.out.println(chain.getValue(c, null, "ignored") + ":" + c.isPropertyResolved());
        System.out.println(chain.getType(c, map, "a") + ":" + chain.isReadOnly(c, map, "a"));
        System.out.println(chain.getCommonPropertyType(c, map) + ":" + c.isPropertyResolved());
        Map<Object,Object> readOnly = Collections.unmodifiableMap(map);
        System.out.println(chain.getType(c, readOnly, 5) + ":" + chain.isReadOnly(c, readOnly, 5));
        try { chain.setValue(c, readOnly, 5, "bad"); }
        catch (PropertyNotWritableException e) { System.out.println(e.getCause().getClass().getName()); }
        try { new MapELResolver(true).setValue(c, map, 5, "bad"); }
        catch (PropertyNotWritableException e) { System.out.println("locked:" + map.get(5)); }
        ResourceBundle labels = new Labels();
        System.out.println(chain.getValue(c, labels, "n") + ":" + chain.getValue(c, labels, "missing")
                + ":" + chain.getValue(c, labels, null) + ":" + chain.isReadOnly(c, labels, "n"));
        try { chain.setValue(c, labels, "n", 8); }
        catch (PropertyNotWritableException e) { System.out.println("bundle locked"); }
        System.out.println(chain.convertToType(c, "x", String.class) + ":" + c.isPropertyResolved());
    }
}
