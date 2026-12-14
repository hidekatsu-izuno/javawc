import java.security.AccessControlContext;
import java.security.AccessController;
import java.security.PrivilegedAction;
import javax.security.auth.Subject;
import javax.security.auth.SubjectDomainCombiner;
@SuppressWarnings("removal")
public class SubjectContextProbe {
    public static void main(String[] args) {
        Subject s = new Subject();
        AccessControlContext initial = AccessController.getContext();
        AccessControlContext snapshot = Subject.doAs(s, (PrivilegedAction<AccessControlContext>)AccessController::getContext);
        System.out.println(Subject.getSubject(snapshot) == s);
        System.out.println(Subject.getSubject(initial) == null);
        System.out.println(Subject.getSubject(AccessController.getContext()) == null);
        SubjectDomainCombiner combiner = new SubjectDomainCombiner(s);
        System.out.println(combiner.getSubject() == s);
        System.out.println(combiner.combine(null,null) == null);
    }
}
