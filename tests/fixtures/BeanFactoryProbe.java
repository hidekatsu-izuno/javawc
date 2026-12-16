import java.beans.Beans;
import java.beans.beancontext.BeanContextSupport;

public class BeanFactoryProbe {
    public BeanFactoryProbe() {}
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
    }
}
