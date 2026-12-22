import java.io.*;
import java.security.*;
import java.security.cert.Certificate;
import java.security.KeyStore.*;
import java.util.*;
import javax.crypto.spec.SecretKeySpec;
import javax.security.auth.callback.*;

public class KeyStoreSpiProbe extends KeyStoreSpi {
    public static final class MemoryProvider extends Provider {
        public MemoryProvider() {
            super("JavawcMemory", "1.0", "In-memory probe");
            put("KeyStore.MEMORY", KeyStoreSpiProbe.class.getName());
        }
    }
    static final class Store extends KeyStore {
        Store(KeyStoreSpi spi, Provider provider) { super(spi, provider, "MEMORY"); }
    }
    private byte[] protectedBytes;
    private Key key;
    private Certificate cert;
    private char[] loaded;
    public Key engineGetKey(String alias, char[] pass) {
        if (!Arrays.equals(pass, "pass".toCharArray())) throw new AssertionError();
        return key;
    }
    public Certificate[] engineGetCertificateChain(String alias) {
        return cert == null ? null : new Certificate[]{cert};
    }
    public Certificate engineGetCertificate(String alias) { return cert; }
    public Date engineGetCreationDate(String alias) { return null; }
    public void engineSetKeyEntry(String alias, Key value, char[] pass, Certificate[] chain) {
        if (!Arrays.equals(pass, "pass".toCharArray())) throw new AssertionError();
        key = value;
        cert = chain == null ? null : chain[0];
    }
    public void engineSetKeyEntry(String alias, byte[] value, Certificate[] chain) { protectedBytes = value; }
    public void engineSetCertificateEntry(String alias, Certificate c) { cert = c; key = null; }
    public void engineDeleteEntry(String alias) { cert = null; key = null; }
    public Enumeration<String> engineAliases() { return Collections.emptyEnumeration(); }
    public boolean engineContainsAlias(String alias) { return key != null || cert != null; }
    public int engineSize() { return engineContainsAlias("") ? 1 : 0; }
    public boolean engineIsKeyEntry(String alias) { return key != null; }
    public boolean engineIsCertificateEntry(String alias) { return cert != null && key == null; }
    public String engineGetCertificateAlias(Certificate c) { return null; }
    public void engineStore(OutputStream out, char[] pass) { throw new AssertionError(); }
    public void engineLoad(InputStream in, char[] pass) {
        if (in != null) throw new AssertionError();
        loaded = pass;
    }

    public static void main(String[] args) throws Exception {
        var s = new KeyStoreSpiProbe();
        var p = new PasswordProtection("pass".toCharArray());
        var key = new SecretKeySpec(new byte[]{1, 2, 3}, "AES");
        var entry = new SecretKeyEntry(key);
        if (s.engineGetEntry("missing", p) != null) throw new AssertionError();
        try {
            s.engineSetEntry("test", entry, null);
            throw new AssertionError();
        } catch (KeyStoreException expected) { System.out.println(expected.getMessage()); }
        s.engineSetEntry("test", entry, p);
        if (!s.engineEntryInstanceOf("test", SecretKeyEntry.class)
                || s.engineEntryInstanceOf("test", PrivateKeyEntry.class)
                || s.engineEntryInstanceOf("test", TrustedCertificateEntry.class)
                || ((SecretKeyEntry) s.engineGetEntry("test", p)).getSecretKey() != key
                || !s.engineGetAttributes("test").isEmpty()) throw new AssertionError();
        try {
            s.engineGetEntry("test", null);
            throw new AssertionError();
        } catch (UnrecoverableKeyException expected) { System.out.println(expected.getMessage()); }
        try {
            s.engineStore(null);
            throw new AssertionError();
        } catch (UnsupportedOperationException expected) { System.out.println("store"); }
        var input = new ByteArrayInputStream(new byte[]{17});
        if (s.engineProbe(input) || input.read() != 17) throw new AssertionError();
        try {
            s.engineProbe(null);
            throw new AssertionError();
        } catch (NullPointerException expected) { System.out.println(expected.getMessage()); }
        s.engineLoad(() -> p);
        if (!Arrays.equals(s.loaded, "pass".toCharArray())) throw new AssertionError();
        s.engineLoad(null);
        if (s.loaded != null) throw new AssertionError();
        s.engineLoad(() -> new CallbackHandlerProtection(callbacks ->
                ((PasswordCallback) callbacks[0]).setPassword("callback".toCharArray())));
        if (!Arrays.equals(s.loaded, "callback".toCharArray())) throw new AssertionError();
        try {
            s.engineLoad(() -> new CallbackHandlerProtection(callbacks -> {
                throw new UnsupportedCallbackException(callbacks[0]);
            }));
            throw new AssertionError();
        } catch (NoSuchAlgorithmException expected) {
            if (!(expected.getCause() instanceof UnsupportedCallbackException)) throw new AssertionError();
            System.out.println(expected.getMessage());
        }
        var provider = new MemoryProvider();
        var registration = provider.getService("KeyStore", "memory");
        if (registration == null || !registration.getClassName().equals(KeyStoreSpiProbe.class.getName())
                || !provider.getServices().contains(registration)) throw new AssertionError();
        provider.remove("KeyStore.MEMORY");
        if (provider.getService("KeyStore", "MEMORY") != null || !provider.getServices().isEmpty())
            throw new AssertionError();
        provider.put("KeyStore.MEMORY", KeyStoreSpiProbe.class.getName());
        var store = new Store(s, provider);
        try {
            store.size();
            throw new AssertionError();
        } catch (KeyStoreException expected) { System.out.println(expected.getMessage()); }
        store.load(null, null);
        if (store.getProvider() != provider || !store.getType().equals("MEMORY")
                || store.size() != 1 || !store.isKeyEntry("test")
                || store.getKey("test", p.getPassword()) != key) throw new AssertionError();
        store.deleteEntry("test");
        if (store.containsAlias("test")) throw new AssertionError();
        byte[] encoded = {3, 4};
        store.setKeyEntry("protected", encoded, null);
        if (!Arrays.equals(s.protectedBytes, encoded)) throw new AssertionError();
        store.setEntry("test", entry, p);
        if (!store.entryInstanceOf("test", SecretKeyEntry.class)
                || ((SecretKeyEntry) store.getEntry("test", p)).getSecretKey() != key
                || !store.getAttributes("test").isEmpty()) throw new AssertionError();
        if (Builder.newInstance(store, p).getKeyStore() != store) throw new AssertionError();
        var builder = Builder.newInstance("MEMORY", provider, p);
        try {
            builder.getProtectionParameter("test");
            throw new AssertionError();
        } catch (IllegalStateException expected) { System.out.println("not loaded"); }
        var first = builder.getKeyStore();
        if (first.getProvider() != provider || first.size() != 0
                || first == builder.getKeyStore() || builder.getProtectionParameter("test") != p)
            throw new AssertionError();
        Security.addProvider(provider);
        try {
            if (KeyStore.getInstance("MEMORY").getProvider() != provider ||
                    KeyStore.getInstance("MEMORY", "JavawcMemory").getProvider() != provider)
                throw new AssertionError();
        } finally { Security.removeProvider("JavawcMemory"); }
        var builtIn = Builder.newInstance("PKCS12", null, p);
        if (builtIn.getKeyStore().size() != 0) throw new AssertionError();
        System.out.println("KeyStoreSpi");
    }
}
