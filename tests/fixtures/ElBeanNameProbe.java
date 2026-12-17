import jakarta.el.BeanNameResolver;
import jakarta.el.PropertyNotWritableException;

public class ElBeanNameProbe {
    static final class Defaults extends BeanNameResolver {}
    static final class Named extends BeanNameResolver {
        public boolean isNameResolved(String name) { return "known".equals(name); }
        public Object getBean(String name) { return isNameResolved(name) ? name : super.getBean(name); }
    }

    static void inspect(BeanNameResolver resolver) {
        System.out.println(resolver.isNameResolved("known") + ":" + resolver.getBean("known")
                + ":" + resolver.getBean("unknown") + ":" + resolver.isReadOnly("known")
                + ":" + resolver.canCreateBean("unknown"));
        try {
            resolver.setBeanValue("known", "new value");
            System.out.println("write accepted");
        } catch (PropertyNotWritableException expected) {
            System.out.println(expected.getMessage());
        }
    }

    public static void main(String[] args) {
        inspect(new Defaults());
        inspect(new Named());
    }
}
