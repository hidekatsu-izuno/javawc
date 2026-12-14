import java.beans.beancontext.*;
import java.util.Collections;
import java.util.Iterator;

@SuppressWarnings({"unchecked", "removal"})
public class BeanContextProbe implements BeanContextMembershipListener,
        BeanContextServicesListener, BeanContextServiceProvider {
    final BeanContextChildSupport child = new BeanContextChildSupport();
    public void childrenAdded(BeanContextMembershipEvent event) {
        System.out.println("added " + event.size() + " " + event.contains(child));
    }
    public void childrenRemoved(BeanContextMembershipEvent event) {
        System.out.println("removed " + event.iterator().hasNext());
    }
    public void serviceAvailable(BeanContextServiceAvailableEvent event) {
        System.out.println("available " + (event.getServiceClass() == String.class));
    }
    public void serviceRevoked(BeanContextServiceRevokedEvent event) {
        System.out.println("revoked " + event.isCurrentServiceInvalidNow());
    }
    public Object getService(BeanContextServices context, Object requestor, Class type, Object selector) {
        return "value-" + selector;
    }
    public void releaseService(BeanContextServices context, Object requestor, Object service) {
        System.out.println("release " + service);
    }
    public Iterator<?> getCurrentServiceSelectors(BeanContextServices context, Class type) {
        return Collections.singleton("one").iterator();
    }
    public static void main(String[] args) throws Exception {
        BeanContextProbe applicant = new BeanContextProbe();
        System.out.println(BeanContext.globalHierarchyLock != null);
        BeanContextChildSupport child = applicant.child;
        child.addPropertyChangeListener("beanContext",
                e -> System.out.println(e.getPropertyName() + " " + (e.getSource() == child)));
        BeanContextServicesSupport context = new BeanContextServicesSupport();
        context.addBeanContextMembershipListener(applicant);
        context.addBeanContextServicesListener(applicant);
        System.out.println(context.add(child));
        System.out.println(context.add(child));
        System.out.println(context.size() + " " + (child.getBeanContext() == context));
        System.out.println(context.addService(String.class, applicant));
        System.out.println(context.hasService(String.class));
        Object selector = context.getCurrentServiceSelectors(String.class).next();
        Object service = context.getService(child, applicant, String.class, selector, applicant);
        System.out.println(service);
        context.releaseService(child, applicant, service);
        context.revokeService(String.class, applicant, true);
        System.out.println(context.hasService(String.class));
        System.out.println(context.remove(child));
        System.out.println(child.getBeanContext() == null);
    }
}
