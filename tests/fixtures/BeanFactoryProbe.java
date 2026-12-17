import java.beans.Beans;
import java.beans.beancontext.BeanContextSupport;

public class BeanFactoryProbe {
    public BeanFactoryProbe() {}
    public static class Fallback {}
    static class Hidden {
        public Hidden() { throw new AssertionError("inaccessible"); }
    }
    public static class Broken {
        public Broken() { throw new IllegalArgumentException("broken"); }
    }
    public static class Fatal {
        public Fatal() { throw new AssertionError("fatal"); }
    }
    static void resources(BeanContextSupport context) throws Exception {
        System.out.println(Beans.instantiate(null, "beans.Value"));
        Object bean = Beans.instantiate(null, Fallback.class.getName(), context);
        System.out.println((bean instanceof Fallback) + ":" + context.contains(bean));
        for (String name : new String[]{"beans.Corrupt", "beans.Truncated", "beans.Missing"}) {
            try {
                Beans.instantiate(null, name, context);
                throw new AssertionError(name);
            } catch (java.io.IOException | ClassNotFoundException expected) {
                System.out.println(name + ":" + expected.getClass().getName());
            }
        }
        ClassLoader loader = new ClassLoader() {
            @Override public java.io.InputStream getResourceAsStream(String name) {
                byte[] bytes = name.equals("beans/BadClose.ser") ? new byte[4]
                        : new byte[]{-84, -19, 0, 5, 0x74, 0, 1, 'x'};
                return new java.io.ByteArrayInputStream(bytes) {
                    @Override public void close() throws java.io.IOException {
                        if (name.equals("beans/Unchecked.ser")) throw new IllegalStateException("unchecked");
                        throw new java.io.IOException("close");
                    }
                };
            }
        };
        try {
            Beans.instantiate(loader, "beans.BadClose");
            throw new AssertionError();
        } catch (java.io.StreamCorruptedException e) {
            System.out.println(e.getSuppressed()[0].getMessage());
        }
        // A completed read survives an IOException during close.
        System.out.println(Beans.instantiate(loader, "beans.Complete"));
        try {
            Beans.instantiate(loader, "beans.Unchecked");
            throw new AssertionError();
        } catch (IllegalStateException expected) {
            System.out.println(expected.getMessage());
        }
        System.out.println(context.size());
    }
    public static void main(String[] args) throws Exception {
        System.out.println(Beans.isDesignTime());
        Beans.setDesignTime(true);
        Beans.setGuiAvailable(false);
        System.out.println(Beans.isDesignTime() + ":" + Beans.isGuiAvailable());
        Beans.setGuiAvailable(true);
        System.out.println(Beans.isGuiAvailable());
        Object bean = Beans.instantiate(null, "BeanFactoryProbe");
        System.out.println(Beans.isInstanceOf(bean, BeanFactoryProbe.class));
        System.out.println(Beans.isInstanceOf(bean, Runnable.class));
        System.out.println(Beans.getInstanceOf(bean, Runnable.class) == bean);
        BeanContextSupport context = new BeanContextSupport();
        Object another = Beans.instantiate(BeanFactoryProbe.class.getClassLoader(), "BeanFactoryProbe", context);
        System.out.println((bean != another) + ":" + context.contains(another));
        for (Class<?> type : new Class<?>[]{Hidden.class, Broken.class, Fatal.class}) {
            try {
                Beans.instantiate(null, type.getName(), context);
                throw new IllegalStateException("unexpected success");
            } catch (ClassNotFoundException ex) {
                System.out.println(ex.getMessage());
                System.out.println(ex.getCause() == ex.getException());
                System.out.println(ex.getCause() instanceof IllegalArgumentException);
            } catch (AssertionError ex) {
                System.out.println(ex.getMessage());
            }
        }
        System.out.println(context.size());
        resources(context);
        ClassLoader serializedNull = new ClassLoader() {
            @Override public java.io.InputStream getResourceAsStream(String name) {
                if (!name.equals("BeanFactoryProbe.ser")) return super.getResourceAsStream(name);
                // Java serialization header followed by TC_NULL.
                return new java.io.ByteArrayInputStream(new byte[]{-84, -19, 0, 5, 0x70});
            }
        };
        System.out.println(Beans.instantiate(serializedNull, "BeanFactoryProbe") instanceof BeanFactoryProbe);
    }
}
