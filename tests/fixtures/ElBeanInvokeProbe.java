import jakarta.el.*;

public class ElBeanInvokeProbe {
    public static class Bean {
        public String echo(Object value) { return "object:" + value; }
        public String echo(String value) { return "string:" + value; }
        public int increment(int n) { return n + 1; }
        public String hello() { return "hello"; }
        public String join(String... parts) { return String.join(",", parts); }
        public void fail() { throw new IllegalStateException("failed"); }
    }
    static class Context extends ELContext {
        public ELResolver getELResolver() { return null; }
        public FunctionMapper getFunctionMapper() { return null; }
        public VariableMapper getVariableMapper() { return null; }
    }
    public static void main(String[] args) {
        ELResolver r = new BeanELResolver();
        Context c = new Context();
        Bean b = new Bean();
        System.out.println(r.invoke(c, b, "hello", null, null) + ":" + c.isPropertyResolved());
        System.out.println(r.invoke(c, b, "echo", null, new Object[]{"yes"}));
        System.out.println(r.invoke(c, b, "echo", new Class[]{Object.class}, new Object[]{"yes"}));
        System.out.println(r.invoke(c, b, "increment", new Class[]{int.class}, new Object[]{"12"}));
        System.out.println(r.invoke(c, b, "join", null, new Object[]{"x","y"}));
        try { r.invoke(c, b, "unknown", null, null); }
        catch (MethodNotFoundException e) { System.out.println("missing"); }
        try { r.invoke(c, b, "fail", null, null); }
        catch (ELException e) { System.out.println(e.getCause().getClass().getName()); }
        c.setPropertyResolved(false);
        System.out.println(r.invoke(c, null, "hello", null, null) + ":" + c.isPropertyResolved());
    }
}
