import java.applet.*;
import java.awt.*;
import java.beans.*;
import java.beans.beancontext.BeanContext;
import java.net.URL;

public class HeadlessAppletProbe implements AppletInitializer, AppletStub {
    public static class Sample extends Applet {
        static Class<?> contextClass() { return AccessibleApplet.class; }
        public Sample() { throw new AssertionError("subclass constructor ran"); }
        public void init() { System.out.println("init " + getParameter("key")); }
    }
    public void initialize(Applet bean, BeanContext context) {
        System.out.println("initialize");
        bean.setStub(this);
    }
    public void activate(Applet bean) { System.out.println("activate " + bean.isActive()); }
    public boolean isActive() { return true; }
    public URL getCodeBase() { return null; }
    public URL getDocumentBase() { return null; }
    public AppletContext getAppletContext() { return null; }
    public String getParameter(String key) { return "value:" + key; }
    public void appletResize(int w, int h) {}

    public static void main(String[] args) throws Exception {
        HeadlessAppletProbe callbacks = new HeadlessAppletProbe();
        System.out.println(Applet.class.getSuperclass().getName());
        System.out.println(Applet.class.getDeclaredMethod("getLocale").getReturnType().getName());
        Class<?> context = Sample.contextClass();
        System.out.println(context.getSuperclass().getName());
        System.out.println(context.getDeclaredConstructor(Applet.class).getParameterCount());
        System.out.println(context.getDeclaredMethod("getAccessibleRole").getReturnType().getName());
        System.out.println(context.getDeclaredMethod("getAccessibleStateSet").getReturnType().getName());
        System.out.println(Component.class.isAssignableFrom(Applet.class));
        for (Class<?> type : new Class<?>[]{AppletInitializer.class, AppletStub.class,
                AppletContext.class, AudioClip.class}) {
            System.out.println(type.isInterface() + "/" + type.getDeclaredMethods().length);
        }
        System.out.println(AppletContext.class.getDeclaredMethod("setStream", String.class,
                java.io.InputStream.class).getExceptionTypes()[0].getName());
        Object plain = Beans.instantiate(null, HeadlessAppletProbe.class.getName(), null, callbacks);
        System.out.println(plain.getClass().getName());
        System.out.println(GraphicsEnvironment.isHeadless());
        try {
            new Applet();
            throw new AssertionError("Applet constructed");
        } catch (HeadlessException expected) {
            System.out.println(expected.getMessage());
        }
        try {
            new Sample();
            throw new AssertionError("Sample constructed");
        } catch (HeadlessException expected) {
            System.out.println(expected.getClass().getName());
        }
        try {
            Applet.class.getDeclaredConstructor().newInstance();
            throw new AssertionError("reflective construction succeeded");
        } catch (java.lang.reflect.InvocationTargetException expected) {
            System.out.println(expected.getCause().getClass().getName());
        }
        try {
            Beans.instantiate(null, Sample.class.getName(), null, callbacks);
            throw new AssertionError("bean constructed");
        } catch (ClassNotFoundException expected) {
            System.out.println(expected.getCause().getClass().getName());
        }
    }
}
