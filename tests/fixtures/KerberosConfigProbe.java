import javax.security.auth.kerberos.KeyTab;

public class KerberosConfigProbe {
    public static void main(String[] args) {
        boolean found = KeyTab.getInstance().exists();
        if (found != Boolean.parseBoolean(args[0])) {
            throw new AssertionError("unexpected keytab visibility " + found);
        }
    }
}
