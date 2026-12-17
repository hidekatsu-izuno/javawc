import java.util.Optional;
import jakarta.el.*;

public class ElCoercionProbe {
    static class Context extends ELContext {
        final CompositeELResolver resolvers = new CompositeELResolver();
        public ELResolver getELResolver() { return resolvers; }
        public FunctionMapper getFunctionMapper() { return null; }
        public VariableMapper getVariableMapper() { return null; }
    }

    static class Custom extends TypeConverter {
        public <T> T convertToType(ELContext c, Object o, Class<T> type) {
            if ("bad".equals(o)) throw new ELException("bad");
            if ("override".equals(o) || "nil".equals(o)) {
                c.setPropertyResolved(true);
                return "nil".equals(o) ? null : type.cast("yes");
            }
            return null;
        }
    }

    static void show(Context c, Object o, Class<?> type) {
        try {
            Object v = c.convertToType(o, type);
            System.out.println(type.getName() + "=[" + v + "]:" + c.isPropertyResolved());
        } catch (ELException e) {
            System.out.println("error:" + c.isPropertyResolved());
        }
    }

    public static void main(String[] args) {
        Context c = new Context();
        c.resolvers.add(new OptionalELResolver());
        c.resolvers.add(new Custom());
        show(c, "override", String.class);
        show(c, "nil", String.class);
        show(c, "bad", String.class);
        show(c, "34", int.class);
        show(c, "wrong", int.class);
        show(c, 35L, Integer.class);
        show(c, 260, Byte.class);
        show(c, "test", char.class);
        show(c, true, boolean.class);
        show(c, "True", Boolean.class);
        show(c, "", Long.class);
        show(c, Optional.of(42), String.class);
        show(c, Optional.empty(), String.class);
        c.setPropertyResolved(true);
        show(c, "override", String.class);
        show(c, "bad", String.class);
        show(c, null, Integer.class);
        show(c, null, int.class);
        show(c, null, String.class);
        show(c, "x", Object.class);
        show(c, 1, boolean.class);
    }
}
