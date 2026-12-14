import javax.security.auth.Subject;
import javax.security.auth.AuthPermission;
import javax.security.auth.x500.X500Principal;
import java.security.PrivilegedAction;
import java.security.PrivilegedActionException;
import java.security.PrivilegedExceptionAction;
import java.util.Set;
import java.util.concurrent.CompletionException;

@SuppressWarnings("removal")
public class SubjectProbe {
    public static void main(String[] args) throws Exception {
        X500Principal alice = new X500Principal("CN=Alice");
        Subject s = new Subject();
        System.out.println(Subject.current() == null);
        System.out.println(s.getPrincipals().add(alice));
        System.out.println(alice.implies(s));
        System.out.println(alice.implies(null));
        s.getPublicCredentials().add("public");
        s.getPrivateCredentials().add("private");
        System.out.print(s);
        Set<String> snapshot = s.getPublicCredentials(String.class);
        s.getPublicCredentials().add(1);
        System.out.println(snapshot.size());
        System.out.println(s.getPrincipals(X500Principal.class).size());
        Subject copy = new Subject(false,s.getPrincipals(),s.getPublicCredentials(),s.getPrivateCredentials());
        System.out.println(copy.equals(s));
        System.out.println(s.hashCode() == copy.hashCode());
        System.out.println(new AuthPermission("createLoginContext").getName());
        System.out.println(new AuthPermission("doAs").implies(new AuthPermission("doAs")));
        boolean ok = Subject.callAs(s, () -> {
            System.out.println(Subject.current() == s);
            System.out.println(Subject.doAs(null, (PrivilegedAction<Boolean>) () -> Subject.current() == null));
            try {
                Subject.doAs(copy, (PrivilegedExceptionAction<Void>) () -> { throw new Exception("checked"); });
            } catch (PrivilegedActionException e) {
                System.out.println(e.getException().getMessage());
            }
            return Subject.current() == s;
        });
        System.out.println(ok);
        try { Subject.callAs(s, () -> { throw new IllegalStateException("boom"); }); }
        catch (CompletionException e) { System.out.println(e.getCause().getMessage()); }
        System.out.println(Subject.current() == null);
        java.util.Iterator<?> iter = s.getPrincipals().iterator();
        iter.next();
        s.setReadOnly();
        try { iter.remove(); } catch (IllegalStateException e) { System.out.println("locked"); }
        try { s.getPublicCredentials().add("x"); } catch (IllegalStateException e) { System.out.println("locked"); }
        System.out.println(s.isReadOnly());
    }
}
