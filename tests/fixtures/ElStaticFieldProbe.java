import jakarta.el.*;

public class ElStaticFieldProbe {
    public static class Parent {
        public static final int NUMBER = 12;
    }
    public static class Values extends Parent {
        static { System.out.println("init"); }
        public static String value = "original";
        public static Object absent;
        public int instance;
        private static int hidden;
    }
    static class Context extends ELContext {
        public ELResolver getELResolver() { return null; }
        public FunctionMapper getFunctionMapper() { return null; }
        public VariableMapper getVariableMapper() { return null; }
    }
    public static void main(String[] args) {
        ELResolver resolver = new StaticFieldELResolver();
        Context c = new Context();
        ELClass base = new ELClass(Values.class);
        System.out.println(resolver.getCommonPropertyType(c, base));
        for (Object key : new Object[]{"NUMBER", "value", "absent", "instance", "hidden", "missing", 1, null}) {
            c.setPropertyResolved(false);
            try { System.out.println(key + ":type=" + resolver.getType(c, base, key) + ":" + c.isPropertyResolved()); }
            catch (PropertyNotFoundException e) { System.out.println(key + ":no type"); }
            c.setPropertyResolved(false);
            try { System.out.println(key + ":value=" + resolver.getValue(c, base, key) + ":" + c.isPropertyResolved()); }
            catch (PropertyNotFoundException e) { System.out.println(key + ":no value"); }
        }
        c.setPropertyResolved(false);
        System.out.println(resolver.isReadOnly(c, base, "value") + ":" + c.isPropertyResolved());
        try { resolver.setValue(c, base, "value", "new"); }
        catch (PropertyNotWritableException e) { System.out.println("readonly:" + Values.value); }
        c.setPropertyResolved(false);
        System.out.println(resolver.getValue(c, Values.class, "value") + ":" + c.isPropertyResolved());
    }
}
