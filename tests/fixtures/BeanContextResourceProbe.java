import java.beans.beancontext.BeanContext;
import java.beans.beancontext.BeanContextChildSupport;
import java.beans.beancontext.BeanContextSupport;
import java.io.InputStream;

@SuppressWarnings("removal")
public class BeanContextResourceProbe {
    public static class Child extends BeanContextChildSupport {
        public Child() {}
    }

    public static void main(String[] args) throws Exception {
        BeanContext context = new BeanContextSupport();
        Child child = (Child) context.instantiateChild(Child.class.getName());
        System.out.println(context.contains(child));
        System.out.println(context == child.getBeanContext());
        String path = "fixtures/context.bin";
        System.out.println(context.getResource(path, child) != null);
        System.out.println(context.getResource("fixtures/missing", child) == null);
        try (InputStream input = context.getResourceAsStream(path, child)) {
            System.out.println(input.read() + "," + input.read() + "," + input.read());
        }
        context.remove(child);
        try {
            context.getResourceAsStream(path, child);
        } catch (IllegalArgumentException expected) {
            System.out.println("removed");
        }
    }
}
