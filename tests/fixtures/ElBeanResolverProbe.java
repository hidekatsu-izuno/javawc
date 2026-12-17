import jakarta.el.*;

public class ElBeanResolverProbe {
    static class Context extends ELContext {
        public ELResolver getELResolver() { return null; }
        public FunctionMapper getFunctionMapper() { return null; }
        public VariableMapper getVariableMapper() { return null; }
    }
    public static class Names extends BeanNameResolver {
        String value = "initial";
        public boolean isNameResolved(String name) { return "key".equals(name) || "fixed".equals(name); }
        public Object getBean(String name) { return value; }
        public boolean isReadOnly(String name) { return "fixed".equals(name); }
        public boolean canCreateBean(String name) { return "create".equals(name); }
        public void setBeanValue(String name, Object v) {
            if (isReadOnly(name)) throw new PropertyNotWritableException();
            value = name + "=" + v;
        }
    }

    public static void main(String[] args) {
        Context c = new Context();
        ELResolver r = new BeanNameELResolver(new Names());
        System.out.println(r.getCommonPropertyType(c, null) + ":" + r.getCommonPropertyType(c, "base"));
        for (Object name : new Object[]{"key", "fixed", "unknown", null, 3}) {
            c.setPropertyResolved(false);
            System.out.println(r.getValue(c, null, name) + ":" + c.isPropertyResolved());
            c.setPropertyResolved(false);
            System.out.println(r.getType(c, null, name) + ":" + c.isPropertyResolved());
            c.setPropertyResolved(false);
            System.out.println(r.isReadOnly(c, null, name) + ":" + c.isPropertyResolved());
        }
        for (String name : new String[]{"unknown", "key", "create", "fixed"}) {
            c.setPropertyResolved(false);
            try {
                r.setValue(c, null, name, "updated");
                boolean resolved = c.isPropertyResolved();
                System.out.println(resolved + ":" + r.getValue(c, null, "key"));
            } catch (PropertyNotWritableException e) { System.out.println("read-only"); }
        }
        c.setPropertyResolved(false);
        System.out.println(r.getValue(c, "base", "key") + ":" + c.isPropertyResolved());
    }
}
