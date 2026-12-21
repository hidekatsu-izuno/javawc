import jakarta.el.*;

public class ElOverloadProbe {
    public static class Options {
        final int n;
        public Options(int n) { this.n = n; }
        public Options(String... values) { this.n = -values.length; }
        public static String number(int n) { return "int:" + n; }
        public static String number(String... values) { return "varargs:" + values.length; }
        public static String fixed(Object o) { return "object"; }
        public static String fixed(int n) { return "int"; }
        public static String boxed(Integer n) { return "boxed"; }
        public static String boxed(int n) { return "primitive"; }
        public static String ambiguous(int n) { return "int"; }
        public static String ambiguous(long n) { return "long"; }
        public static String numeric(Integer n) { return "integer"; }
        public static String numeric(String s) { return "text"; }
        public int plus(int value) { return n + value; }
        public int total(int... values) {
            int result = 0;
            for (int value : values) result += value;
            return result;
        }
    }
    static class Context extends ELContext {
        public ELResolver getELResolver() { return null; }
        public FunctionMapper getFunctionMapper() { return null; }
        public VariableMapper getVariableMapper() { return null; }
    }
    public static void main(String[] args) {
        ELContext c = new Context();
        ELResolver r = new StaticFieldELResolver();
        ELClass base = new ELClass(Options.class);
        Object[] values = {"12"};
        System.out.println(r.invoke(c, base, "number", null, values));
        System.out.println(r.invoke(c, base, "number", null, new Object[]{"bad"}));
        System.out.println(r.invoke(c, base, "fixed", null, values));
        System.out.println(r.invoke(c, base, "boxed", null, new Object[]{7}));
        System.out.println(r.invoke(c, base, "numeric", null, new Object[]{7L}));
        try { System.out.println(r.invoke(c, base, "ambiguous", null, values)); }
        catch (MethodNotFoundException expected) { System.out.println("ambiguous"); }
        Options o = (Options) r.invoke(c, base, "<init>", null, values);
        System.out.println(o.n);
        ELResolver bean = new BeanELResolver();
        System.out.println(bean.invoke(c, o, "plus", null, values));
        System.out.println(bean.invoke(c, o, "total", null, new Object[]{"2", "3"}));
        try { System.out.println(bean.invoke(c, o, "plus", null, new Object[]{"bad"})); }
        catch (MethodNotFoundException expected) { System.out.println("no conversion"); }
        System.out.println(values[0].getClass());
    }
}
