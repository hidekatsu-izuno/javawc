import java.beans.PropertyVetoException;
import java.beans.beancontext.BeanContextChild;
import java.beans.beancontext.BeanContextChildSupport;
import java.beans.beancontext.BeanContextMembershipEvent;
import java.beans.beancontext.BeanContextMembershipListener;
import java.beans.beancontext.BeanContextProxy;
import java.beans.beancontext.BeanContextSupport;

@SuppressWarnings({"unchecked", "removal"})
public class BeanContextTransferProbe implements BeanContextProxy, BeanContextMembershipListener {
    final BeanContextChildSupport child = new BeanContextChildSupport();

    public BeanContextChild getBeanContextProxy() {
        return child;
    }
    public void childrenAdded(BeanContextMembershipEvent event) {
        System.out.println("added " + event.size() + " " + event.contains(this) + " " + event.contains(child));
    }
    public void childrenRemoved(BeanContextMembershipEvent event) {
        System.out.println("removed " + event.size() + " " + event.contains(this) + " " + event.contains(child));
    }

    public static void main(String[] args) {
        BeanContextSupport context = new BeanContextSupport();
        BeanContextTransferProbe proxy = new BeanContextTransferProbe();
        context.addBeanContextMembershipListener(proxy);
        context.add(proxy);
        System.out.println(context.size() + " " + (proxy.child.getBeanContext() == context));
        context.remove(proxy.child);
        System.out.println(context.size() + " " + (proxy.child.getBeanContext() == null));
        context.add(proxy);
        context.remove(proxy);
        System.out.println(context.size() + " " + (proxy.child.getBeanContext() == null));

        BeanContextChildSupport veto = new BeanContextChildSupport();
        veto.addVetoableChangeListener("beanContext", e -> { throw new PropertyVetoException("no", e); });
        try {
            context.add(veto);
        } catch (IllegalStateException expected) {
            System.out.println("veto");
        }
        System.out.println(context.size());
        context.add(veto);
        System.out.println(context.size());

        BeanContextChildSupport moving = new BeanContextChildSupport();
        BeanContextSupport next = new BeanContextSupport();
        context.add(moving);
        next.add(moving);
        System.out.println(context.contains(moving) + " " + next.contains(moving));
        System.out.println(moving.getBeanContext() == next);
    }
}
