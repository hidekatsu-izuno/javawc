import jakarta.security.auth.message.callback.CallerPrincipalCallback;
import jakarta.security.auth.message.callback.GroupPrincipalCallback;
import jakarta.security.auth.message.callback.PasswordValidationCallback;
import jakarta.transaction.Transactional;
import jakarta.websocket.OnMessage;
import jakarta.xml.bind.annotation.XmlRootElement;
import javax.security.auth.Subject;
import javax.security.auth.callback.Callback;

@XmlRootElement(name = "entry")
@Transactional
public class JakartaExtensionsProbe {
    @OnMessage public void receive(String text) {}

    public static void main(String[] args) throws Exception {
        Subject subject = new Subject();
        CallerPrincipalCallback caller = new CallerPrincipalCallback(subject, "alice");
        Callback callback = caller;
        System.out.println(callback == caller && caller.getSubject() == subject);
        System.out.println(caller.getName());
        System.out.println(caller.getPrincipal() == null);
        String[] groups = {"users"};
        GroupPrincipalCallback group = new GroupPrincipalCallback(subject, groups);
        System.out.println(group.getSubject() == subject && group.getGroups() == groups);
        char[] input = {'x', 'y'};
        PasswordValidationCallback validation = new PasswordValidationCallback(subject, "alice", input);
        char[] stored = validation.getPassword();
        System.out.println(validation.getSubject() == subject && stored != input && stored[0] == 'x');
        System.out.println(validation.getUsername());
        System.out.println(validation.getResult());
        validation.setResult(true);
        validation.clearPassword();
        System.out.println(validation.getResult() && stored[0] == ' ' && stored[1] == ' ' && input[0] == 'x');
        validation = new PasswordValidationCallback(subject, null, null);
        validation.clearPassword();
        System.out.println(validation.getPassword() == null);

        Class<JakartaExtensionsProbe> type = JakartaExtensionsProbe.class;
        XmlRootElement element = type.getAnnotation(XmlRootElement.class);
        System.out.println(element.name());
        System.out.println(element.namespace());
        Transactional tx = type.getAnnotation(Transactional.class);
        System.out.println(tx.value().name());
        System.out.println(tx.rollbackOn().length);
        System.out.println(type.getMethod("receive", String.class).getAnnotation(OnMessage.class).maxMessageSize());
    }
}
