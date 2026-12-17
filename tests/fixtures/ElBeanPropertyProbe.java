import jakarta.el.*;

public class ElBeanPropertyProbe {
    public static class Bean {
        String text = "init";
        public String getText() { return text; }
        public void setText(String v) { text = v; }
        public boolean isReady() { return true; }
        public String getURL() { return "url"; }
        public void setOnly(String v) { text = v; }
        public String getBroken() { throw new IllegalArgumentException("failure"); }
    }
    static class Context extends ELContext {
        public ELResolver getELResolver() { return null; }
        public FunctionMapper getFunctionMapper() { return null; }
        public VariableMapper getVariableMapper() { return null; }
    }
    public static void main(String[] args) {
        Context c = new Context();
        Bean bean = new Bean();
        ELResolver r = new BeanELResolver();
        System.out.println(r.getCommonPropertyType(c, bean) + ":" + r.getCommonPropertyType(c, null));
        for (String key : new String[]{"text","ready","URL","only","unknown",null}) {
            c.setPropertyResolved(false);
            try { System.out.println(key + ":" + r.getType(c, bean, key) + ":" + r.isReadOnly(c, bean, key)
                    + ":" + c.isPropertyResolved()); }
            catch (ELException e) { System.out.println(e.getClass().getName()); }
            c.setPropertyResolved(false);
            try { System.out.println(r.getValue(c, bean, key) + ":" + c.isPropertyResolved()); }
            catch (ELException e) { System.out.println(e.getClass().getName()); }
        }
        r.setValue(c, bean, "text", "written");
        System.out.println(bean.text);
        r.setValue(c, bean, "only", "second");
        System.out.println(bean.text);
        try { r.setValue(c, bean, "ready", false); }
        catch (PropertyNotWritableException e) { System.out.println("read-only"); }
        try { r.getValue(c, bean, "broken"); }
        catch (ELException e) { System.out.println(e.getCause().getClass().getName()); }
        r = new BeanELResolver(true);
        System.out.println(r.getType(c, bean, "text") + ":" + r.isReadOnly(c, bean, "text"));
        try { r.setValue(c, bean, "text", "new"); }
        catch (PropertyNotWritableException e) { System.out.println("read-only:" + bean.text); }
    }
}
