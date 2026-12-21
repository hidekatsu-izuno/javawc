import java.io.InputStream;
import java.io.OutputStream;
import java.security.*;
import java.util.Collections;
import java.util.Enumeration;

@SuppressWarnings({"removal", "deprecation"})
public class LegacyIdentityProbe {
    static final class Entry extends Identity {
        Entry(String name) { super(name); }
        Entry(String name, IdentityScope scope) throws KeyManagementException { super(name, scope); }
    }
    static final class User extends Signer {
        User(String name) { super(name); }
    }
    static final class Registry extends IdentityScope {
        Identity member;
        Registry(String name) { super(name); }
        static void publish(IdentityScope scope) { setSystemScope(scope); }
        public int size() { return member == null ? 0 : 1; }
        public Identity getIdentity(String name) { return member != null && member.getName().equals(name) ? member : null; }
        public Identity getIdentity(PublicKey key) { return member != null && member.getPublicKey() == key ? member : null; }
        public void addIdentity(Identity id) throws KeyManagementException {
            if (member != null || id.getScope() != null) throw new KeyManagementException();
            member = id;
        }
        public void removeIdentity(Identity id) { if (member == id) member = null; }
        public Enumeration<Identity> identities() { return Collections.enumeration(Collections.singletonList(member)); }
    }
    static final class KeyData implements PublicKey, PrivateKey {
        final byte id;
        final String format;
        KeyData(int id, String format) { this.id = (byte) id; this.format = format; }
        public String getAlgorithm() { return "test"; }
        public String getFormat() { return format; }
        public byte[] getEncoded() { return new byte[] {id}; }
    }
    static final class Cert implements java.security.Certificate {
        final PublicKey key;
        Cert(PublicKey key) { this.key = key; }
        public Principal getPrincipal() { return new Entry("Alice"); }
        public Principal getGuarantor() { return new Entry("Bob"); }
        public PublicKey getPublicKey() { return key; }
        public String getFormat() { return "test"; }
        public void encode(OutputStream out) {}
        public void decode(InputStream in) {}
        public String toString(boolean detailed) { return "certificate"; }
    }
    public static void main(String[] args) throws Exception {
        Registry scope = new Registry("local");
        Registry.publish(scope);
        if (IdentityScope.getSystemScope() != scope) throw new AssertionError();
        Registry.publish(null);
        Entry entry = new Entry("Alice", scope);
        System.out.println(scope);
        System.out.println(entry.toString(true));
        System.out.println(entry.equals(new Entry("alice")));
        if (scope.getIdentity((Principal)entry) != entry) throw new AssertionError();
        KeyData key = new KeyData(1, "abc");
        Cert first = new Cert(key);
        entry.addCertificate(first);
        entry.addCertificate(new Cert(new KeyData(1, "ABC")));
        entry.certificates()[0] = null;
        if (entry.certificates()[0] != first || entry.getPublicKey() != key) throw new AssertionError();
        try {
            entry.addCertificate(new Cert(new KeyData(2, "abc")));
            throw new AssertionError();
        } catch (KeyManagementException expected) { System.out.println(expected.getMessage()); }
        entry.removeCertificate(first);
        entry.setInfo("active");
        System.out.println(entry.toString(true));
        entry.setPublicKey(key);
        System.out.println(entry.certificates().length);
        User user = new User("Sam");
        user.setKeyPair(new KeyPair(key, key));
        if (user.getPrivateKey() != key || user.getPublicKey() != key) throw new AssertionError();
        System.out.println(user.toString(true));
        try {
            user.setKeyPair(new KeyPair(key, null));
            throw new AssertionError();
        } catch (InvalidParameterException expected) { System.out.println("invalid"); }
    }
}
