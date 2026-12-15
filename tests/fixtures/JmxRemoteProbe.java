import java.io.IOException;
import java.security.Principal;
import javax.management.Notification;
import javax.management.remote.*;
import javax.security.auth.Subject;

public class JmxRemoteProbe implements JMXAddressable, JMXAuthenticator {
    public JMXServiceURL getAddress() {
        try {
            return new JMXServiceURL("service:jmx:rmi://localhost");
        } catch (IOException e) {
            throw new AssertionError(e);
        }
    }

    public Subject authenticate(Object credentials) {
        if (!"token".equals(credentials)) throw new SecurityException();
        return new Subject();
    }

    static void invalid(int index, Notification note) {
        try {
            switch (index) {
                case 0: new JMXPrincipal(null); break;
                case 1: new JMXConnectionNotification(null, "s", "id", -1, null, null); break;
                case 2: new JMXConnectionNotification("t", null, "id", 0, null, null); break;
                case 3: new JMXConnectionNotification("t", "s", null, 0, null, null); break;
                case 4: new JMXConnectionNotification("t", "s", "id", -1, null, null); break;
                case 5: new TargetedNotification(null, null); break;
                case 6: new TargetedNotification(note, null); break;
                case 7: new NotificationResult(-1, -1, null); break;
                case 8: new NotificationResult(-1, 0, new TargetedNotification[0]); break;
                case 9: new NotificationResult(0, -1, new TargetedNotification[0]); break;
            }
            throw new AssertionError(index);
        } catch (IllegalArgumentException | NullPointerException e) {
            System.out.println(e);
        }
    }

    public static void main(String[] args) throws Exception {
        JMXAddressable address = new JmxRemoteProbe();
        JMXAuthenticator auth = new JmxRemoteProbe();
        System.out.println(address.getAddress());
        System.out.println(auth.authenticate("token") != null);
        Principal p = new JMXPrincipal("alice");
        System.out.println(p.getName() + "/" + p + "/" + p.hashCode());
        System.out.println(p.equals(new JMXPrincipal("alice")) && !p.equals(null)
                && !p.equals("alice") && !p.equals(new JMXPrincipal("bob")));
        JMXConnectionNotification n = new JMXConnectionNotification(
                JMXConnectionNotification.OPENED, "server", "client", Long.MAX_VALUE, "ok", p);
        System.out.println(n.getConnectionId() + "/" + n.getType() + "/" + n.getMessage());
        System.out.println(n.getSource() + "/" + n.getSequenceNumber() + "/"
                + (n.getTimeStamp() > 0) + "/" + (n.getUserData() == p));
        TargetedNotification t = new TargetedNotification(n, 42);
        System.out.println(t.getListenerID() + "/" + (t.getNotification() == n));
        System.out.println(t);
        TargetedNotification[] items = {t, null};
        NotificationResult r = new NotificationResult(Long.MAX_VALUE, 0, items);
        items[0] = null;
        r.getTargetedNotifications()[0] = null;
        System.out.println(r);
        System.out.println(r.getTargetedNotifications()[0] == t);
        items = new TargetedNotification[0];
        System.out.println(new NotificationResult(0, 0, items).getTargetedNotifications() == items);
        Throwable cause = new Exception("cause");
        Error error = new Error("error");
        IOException provider = new JMXProviderException("failed", cause);
        IOException server = new JMXServerErrorException("remote", error);
        System.out.println(provider.getMessage() + "/" + (provider.getCause() == cause));
        System.out.println(server.getMessage() + "/" + (server.getCause() == error));
        System.out.println(new JMXProviderException().getMessage());
        System.out.println(new JMXProviderException("message").getCause());
        for (int i = 0; i < 10; i++) invalid(i, n);
    }
}
