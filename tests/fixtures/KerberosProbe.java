import java.security.PermissionCollection;
import java.util.Arrays;
import java.util.Date;
import javax.security.auth.RefreshFailedException;
import javax.security.auth.kerberos.*;

@SuppressWarnings("removal")
public class KerberosProbe {
    public static void main(String[] args) throws Exception {
        KerberosPrincipal user = new KerberosPrincipal("user@EXAMPLE.COM");
        KerberosPrincipal server = new KerberosPrincipal("HTTP/LOCALHOST@EXAMPLE.COM", 3);
        System.out.println(user + " " + user.getRealm() + " " + server.getName() + " " + server.getNameType());
        System.out.println(new KerberosPrincipal(user.getName(), 0).equals(user) + " " + user.hashCode());
        try { new KerberosPrincipal("bad@"); } catch (IllegalArgumentException expected) { System.out.println("invalid realm"); }
        ServicePermission service = new ServicePermission("*", "ACCEPT, initiate");
        ServicePermission target = new ServicePermission("service@EXAMPLE.COM", "accept");
        System.out.println(service.getActions() + " " + service.implies(target) + " " + target.implies(service));
        PermissionCollection permissions = service.newPermissionCollection();
        permissions.add(service);
        System.out.println(permissions.implies(target));
        DelegationPermission delegate = new DelegationPermission("\"user@R\" \"service@R\"");
        System.out.println(delegate.implies(new DelegationPermission("\"user@R\"  \"service@R\"")));
        System.out.println(KeyTab.getInstance(user).getPrincipal().equals(user) + " " + KeyTab.getUnboundInstance().isBound());
        byte[] data = {1, 2, 3};
        KerberosKey key = new KerberosKey(user, data, 17, 3);
        EncryptionKey raw = new EncryptionKey(data, 17);
        KerberosCredMessage message = new KerberosCredMessage(user, server, data);
        data[0] = 5;
        System.out.println(key.getAlgorithm() + " " + raw.getFormat() + " " + raw.getKeyType() + " " + key.getVersionNumber());
        System.out.println(key.getPrincipal() + " " + key.hashCode() + " " + message.hashCode() + " " + raw.hashCode());
        System.out.println(key + " " + raw + " " + message);
        System.out.println(Arrays.equals(raw.getEncoded(), key.getEncoded()) + " " + message.getEncoded()[0]);
        for (String algorithm : new String[]{"AES128", "AES256"}) {
            KerberosKey derived = new KerberosKey(user, "example".toCharArray(), algorithm);
            System.out.println(derived.getKeyType() + " " + derived.getEncoded().length + " " + derived.hashCode());
            derived.destroy();
        }
        boolean[] flags = {false, true, false, true};
        Date auth = new Date(42);
        KerberosTicket ticket = new KerberosTicket(data, user, server, data, 17, flags, auth, null, new Date(9000), new Date(8000), null);
        auth.setTime(60);
        flags[1] = false;
        System.out.println(ticket.getClient() + " " + ticket.getServer() + " " + ticket.getSessionKeyType());
        System.out.println(ticket.isForwardable() + " " + ticket.isForwarded() + " " + ticket.isProxiable() + " " + ticket.getFlags().length);
        System.out.println(ticket.getAuthTime().getTime() + " " + ticket.getStartTime().getTime() + " " + ticket.getEndTime().getTime());
        System.out.println(ticket.isCurrent() + " " + ticket.getRenewTill() + " " + ticket.getSessionKey().getAlgorithm());
        try { ticket.refresh(); } catch (RefreshFailedException expected) { System.out.println("non-renewable"); }
        ticket.destroy();
        key.destroy();
        message.destroy();
        raw.destroy();
        System.out.println(ticket.isDestroyed() + " " + ticket.isForwardable() + " " + ticket.getFlags());
        System.out.println(key.isDestroyed() + " " + message.isDestroyed() + " " + raw.isDestroyed());
        try { key.getEncoded(); } catch (IllegalStateException expected) { System.out.println("destroyed"); }
    }
}
