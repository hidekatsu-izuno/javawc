import jakarta.el.*;

public class ElConverterProbe {
    static class Context extends ELContext {
        final CompositeELResolver resolver = new CompositeELResolver();
        public ELResolver getELResolver() { return resolver; }
        public FunctionMapper getFunctionMapper() { return null; }
        public VariableMapper getVariableMapper() { return null; }
    }

    static class Convert extends TypeConverter {
        int calls;
        public <T> T convertToType(ELContext context, Object source, Class<T> type) {
            calls++;
            if (type != String.class) return null;
            context.setPropertyResolved(true);
            return source == null ? null : type.cast("value=" + source);
        }
    }

    public static void main(String[] args) {
        ELClass represented = new ELClass(String.class);
        System.out.println(represented.getKlass() == String.class);
        Context c = new Context();
        Convert first = new Convert();
        Convert last = new Convert();
        c.resolver.add(first);
        c.resolver.add(last);
        System.out.println(c.resolver.convertToType(c, 4, String.class) + ":" + c.isPropertyResolved());
        System.out.println(c.resolver.convertToType(c, null, String.class) + ":" + c.isPropertyResolved());
        System.out.println(c.resolver.convertToType(c, "a", Integer.class) + ":" + c.isPropertyResolved());
        System.out.println(first.calls + ":" + last.calls);
        c.setPropertyResolved(true);
        first.setValue(c, null, "key", 1);
        System.out.println(first.getType(c, null, "key") + ":" + first.getValue(c, null, "key")
                + ":" + first.getCommonPropertyType(c, null) + ":" + first.isReadOnly(c, null, "key")
                + ":" + c.isPropertyResolved());
    }
}
