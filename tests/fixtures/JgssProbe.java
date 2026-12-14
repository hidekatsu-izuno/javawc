import java.io.ByteArrayInputStream;
import java.util.Arrays;
import org.ietf.jgss.*;

public class JgssProbe {
    private static void identifiers() throws Exception {
        Oid[] names = { GSSName.NT_USER_NAME, GSSName.NT_HOSTBASED_SERVICE,
                GSSName.NT_ANONYMOUS, GSSName.NT_MACHINE_UID_NAME,
                GSSName.NT_STRING_UID_NAME, GSSName.NT_EXPORT_NAME };
        for (Oid name : names) {
            byte[] der = name.getDER();
            Oid decoded = new Oid(der);
            der[0] = 0;
            System.out.println(name + " " + decoded.hashCode() + " " + name.equals(decoded)
                    + " " + decoded.containedIn(names) + " " + Arrays.equals(decoded.getDER(), name.getDER()));
        }
        Oid longArc = new Oid("2.123.123456789012345678901234567890");
        System.out.println(new Oid(longArc.getDER()) + " " + longArc.containedIn(names));
        ByteArrayInputStream stream = new ByteArrayInputStream(new byte[]{6, 2, 42, 3, 11});
        System.out.println(new Oid(stream) + " " + stream.read());
        try {
            new Oid("1.40.0");
            throw new AssertionError();
        } catch (GSSException expected) {
            System.out.println(expected.getMajor() + " " + expected.getMessage());
        }
        try {
            new Oid(new byte[]{6, 2, 42});
            throw new AssertionError();
        } catch (GSSException expected) {
            System.out.println(expected.getMajor() + " " + expected.getMessage());
        }
    }

    private static void values() {
        GSSException error = new GSSException(0);
        System.out.println(error.getMajor() + " " + error);
        error.setMinor(9, "local status");
        System.out.println(error.getMinor() + " " + error.getMinorString() + " " + error.getMessage());
        System.out.println(new GSSException(GSSException.NO_CONTEXT, 3, "missing context"));
        MessageProp prop = new MessageProp(true);
        System.out.println(prop.getQOP() + " " + prop.getPrivacy() + " " + prop.getMinorString());
        prop.setQOP(7);
        prop.setPrivacy(false);
        prop.setSupplementaryStates(true, false, true, false, 5, "state");
        System.out.println(prop.getQOP() + " " + prop.getPrivacy() + " " + prop.isDuplicateToken()
                + " " + prop.isOldToken() + " " + prop.isUnseqToken() + " " + prop.isGapToken()
                + " " + prop.getMinorStatus() + " " + prop.getMinorString());
        byte[] data = {1, 2, 3};
        ChannelBinding binding = new ChannelBinding(data);
        ChannelBinding same = new ChannelBinding(null, null, data);
        data[0] = 10;
        binding.getApplicationData()[1] = 20;
        System.out.println(binding.equals(same) + " " + (binding.hashCode() == same.hashCode())
                + " " + Arrays.toString(binding.getApplicationData()));
    }

    private static void names() throws Exception {
        GSSManager manager = GSSManager.getInstance();
        Oid kerberos = new Oid("1.2.840.113554.1.2.2");
        System.out.println(kerberos.containedIn(manager.getMechs()));
        System.out.println(GSSName.NT_USER_NAME.containedIn(manager.getNamesForMech(kerberos)));
        System.out.println(kerberos.containedIn(manager.getMechsForName(GSSName.NT_USER_NAME)));
        GSSName user = manager.createName("alice@EXAMPLE.ORG", GSSName.NT_USER_NAME, kerberos);
        GSSName restored = manager.createName(user.export(), GSSName.NT_EXPORT_NAME);
        System.out.println(user + " " + user.getStringNameType() + " " + user.isAnonymous()
                + " " + user.isMN() + " " + user.equals(restored) + " " + user.equals(user.canonicalize(kerberos)));
        GSSContext context = manager.createContext(user, kerberos, null, 123);
        context.requestMutualAuth(false);
        context.requestCredDeleg(true);
        System.out.println(context.isInitiator() + " " + context.getMech() + " " + context.getLifetime()
                + " " + context.getMutualAuthState() + " " + context.getCredDelegState()
                + " " + context.isEstablished());
        try {
            context.wrap(new byte[]{42}, 0, 1, new MessageProp(0, true));
            throw new AssertionError();
        } catch (GSSException expected) {
            System.out.println(expected.getMajor() == GSSException.NO_CONTEXT);
        }
        context.dispose();
    }

    public static void main(String[] args) throws Exception {
        identifiers();
        values();
        names();
    }
}
