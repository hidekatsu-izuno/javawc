import jakarta.el.*;
import java.util.*;

public class ElOptionalProbe {
    static class Context extends ELContext {
        final CompositeELResolver resolvers = new CompositeELResolver();
        public ELResolver getELResolver() { return resolvers; }
        public FunctionMapper getFunctionMapper() { return null; }
        public VariableMapper getVariableMapper() { return null; }
        public <T> T convertToType(Object value, Class<T> type) {
            if (type == String.class) return type.cast("convert:" + value);
            throw new ELException("no");
        }
    }

    static class Methods extends MapELResolver {
        public Object invoke(ELContext c, Object base, Object method, Class<?>[] types, Object[] args) {
            c.setPropertyResolved(base, method);
            return base + ":" + method + ":" + types[0].getName() + ":" + args[0];
        }
    }

    public static void main(String[] args) {
        Context c = new Context();
        ELResolver r = new OptionalELResolver();
        c.resolvers.add(r);
        c.resolvers.add(new Methods());
        Object empty = Optional.empty(), full = Optional.of("content");
        Map<String,Object> m = new HashMap<>();
        m.put("k", 42);
        System.out.println(r.getValue(c, full, null));
        System.out.println(r.getValue(c, Optional.of(m), "k") + ":" + c.isPropertyResolved());
        c.setPropertyResolved(false);
        System.out.println(r.getValue(c, empty, "k") + ":" + c.isPropertyResolved());
        c.setPropertyResolved(false);
        System.out.println(r.getValue(c, "plain", null) + ":" + c.isPropertyResolved());
        System.out.println(r.getCommonPropertyType(c, full) + ":" + r.getCommonPropertyType(c, null));
        System.out.println(r.isReadOnly(c, full, "key") + ":" + r.getType(c, full, "key"));
        c.setPropertyResolved(false);
        try { r.setValue(c, full, null, 3); }
        catch (PropertyNotWritableException e) { System.out.println("read-only:" + c.isPropertyResolved()); }
        System.out.println(r.invoke(c, full, "method", new Class<?>[]{Integer.class}, new Object[]{5}));
        c.setPropertyResolved(false);
        System.out.println(r.invoke(c, empty, "method", null, null) + ":" + c.isPropertyResolved());
        System.out.println(r.convertToType(c, full, String.class));
        System.out.println(r.convertToType(c, empty, String.class));
        System.out.println(r.convertToType(c, Optional.of(2), String.class));
        c.setPropertyResolved(false);
        System.out.println(r.convertToType(c, full, Integer.class) + ":" + c.isPropertyResolved());
    }
}
