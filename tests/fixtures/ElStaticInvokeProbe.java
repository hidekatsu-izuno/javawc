import jakarta.el.*;

public class ElStaticInvokeProbe {
    public static class Example {
        final String text;
        public Example(String text) { this.text = text; }
        public static String name(String value) { return "string:" + value; }
        public static String name(Object value) { return "object:" + value; }
        public static int twice(int value) { return value * 2; }
        public static int sum(String ignored, int... values) {
            int result = 0;
            for (int value : values) result += value;
            return result;
        }
        public static int answer() { return 42; }
        public static void fail() { throw new IllegalArgumentException("bad"); }
        public int instance() { return 3; }
    }
    static class Context extends ELContext {
        public ELResolver getELResolver() { return null; }
        public FunctionMapper getFunctionMapper() { return null; }
        public VariableMapper getVariableMapper() { return null; }
    }
    public static void main(String[] args) {
        ELResolver resolver = new StaticFieldELResolver();
        Context c = new Context();
        ELClass base = new ELClass(Example.class);
        System.out.println(resolver.invoke(c, base, "answer", null, null) + ":" + c.isPropertyResolved());
        System.out.println(resolver.invoke(c, base, "name", null, new Object[]{"hi"}));
        System.out.println(resolver.invoke(c, base, "name", new Class[]{Object.class}, new Object[]{"hi"}));
        System.out.println(resolver.invoke(c, base, "twice", new Class[]{int.class}, new Object[]{7}));
        System.out.println(((Example) resolver.invoke(c, base, "<init>", null, new Object[]{"created"})).text);
        if (args.length == 0) {
            System.out.println(resolver.invoke(c, base, "sum", null, new Object[]{"label", 3, 7}));
            System.out.println(resolver.invoke(c, base, "sum", null, new Object[]{"label"}));
        }
        for (String name : new String[]{"instance", "unknown", "fail"}) {
            c.setPropertyResolved(false);
            try { System.out.println(resolver.invoke(c, base, name, null, null)); }
            catch (RuntimeException e) { System.out.println(name + ":" + e.getClass().getName() + ":" + c.isPropertyResolved()); }
        }
    }
}
