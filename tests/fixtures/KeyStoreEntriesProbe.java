import java.security.KeyStore;
import java.security.KeyStore.Builder;
import java.security.KeyStore.CallbackHandlerProtection;
import java.security.KeyStore.SecretKeyEntry;
import java.security.KeyStore.Entry.Attribute;
import java.util.HashSet;
import javax.crypto.spec.SecretKeySpec;
import javax.security.auth.callback.CallbackHandler;

public class KeyStoreEntriesProbe {
    private static final class Marker implements Attribute {
        public String getName() { return "marker"; }
        public String getValue() { return "ok"; }
    }

    public static void main(String[] args) throws Exception {
        SecretKeySpec key = new SecretKeySpec(new byte[16], "AES");
        HashSet<Attribute> attributes = new HashSet<>();
        attributes.add(new Marker());
        SecretKeyEntry entry = new SecretKeyEntry(key, attributes);
        attributes.clear();
        System.out.println(entry + ":" + (key == entry.getSecretKey()));
        System.out.println(entry.getAttributes().size() + ":" + new SecretKeyEntry(key).getAttributes().size());
        try {
            entry.getAttributes().clear();
            throw new AssertionError();
        } catch (UnsupportedOperationException expected) {
            System.out.println("immutable");
        }
        try {
            new CallbackHandlerProtection(null);
            throw new AssertionError();
        } catch (NullPointerException expected) {
            System.out.println(expected.getMessage());
        }
        CallbackHandler handler = callbacks -> {};
        CallbackHandlerProtection protection = new CallbackHandlerProtection(handler);
        System.out.println(protection.getCallbackHandler() == handler);
        KeyStore store = KeyStore.getInstance("JKS");
        try {
            Builder.newInstance(store, protection);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        store.load(null, null);
        Builder builder = Builder.newInstance(store, protection);
        try {
            builder.getProtectionParameter("test");
            throw new AssertionError();
        } catch (IllegalStateException expected) {
            System.out.println(expected.getMessage());
        }
        System.out.println(builder.getKeyStore() == store);
        System.out.println(builder.getProtectionParameter("test") == protection);
        System.out.println(store.entryInstanceOf("absent", SecretKeyEntry.class));
        try {
            store.store((KeyStore.LoadStoreParameter) null);
            throw new AssertionError();
        } catch (UnsupportedOperationException expected) {
            System.out.println("no parameters");
        }
    }
}
