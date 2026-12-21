import java.io.*;
import java.security.*;
import java.util.Arrays;
import javax.security.auth.callback.PasswordCallback;

public class KeyStoreFileProbe {
    static final char[] password = "changeit".toCharArray();

    static void check(File file) throws Exception {
        KeyStore store = KeyStore.getInstance(file, password);
        System.out.println(store.getType() + ":" + store.size() + ":" + store.containsAlias("probe"));
        KeyStore.PasswordProtection protection = new KeyStore.PasswordProtection(password);
        KeyStore viaParam = KeyStore.getInstance(file, () -> protection);
        System.out.println(viaParam.getType() + ":" + viaParam.getCertificate("probe").equals(store.getCertificate("probe")));
        KeyStore.Builder builder = KeyStore.Builder.newInstance(file, protection);
        try {
            builder.getProtectionParameter("probe");
            throw new AssertionError();
        } catch (IllegalStateException expected) {
            System.out.println("not loaded");
        }
        KeyStore first = builder.getKeyStore();
        System.out.println(first.getType() + ":" + (first == builder.getKeyStore())
                + ":" + (protection == builder.getProtectionParameter("probe")));
        KeyStore.Builder explicit = KeyStore.Builder.newInstance(store.getType(), store.getProvider(), file, protection);
        System.out.println(explicit.getKeyStore().getKey("probe", password).getAlgorithm());
        int[] calls = {0};
        KeyStore.Builder prompted = KeyStore.Builder.newInstance(file,
            new KeyStore.CallbackHandlerProtection(callbacks -> {
                PasswordCallback cb = (PasswordCallback) callbacks[0];
                cb.setPassword(++calls[0] < 3 ? "wrong".toCharArray() : password);
            }));
        System.out.println(prompted.getKeyStore().size() + ":" + calls[0]);
        KeyStore.PasswordProtection recovered = (KeyStore.PasswordProtection) prompted.getProtectionParameter("probe");
        System.out.println(Arrays.equals(password, recovered.getPassword()));
    }

    public static void main(String[] args) throws Exception {
        File jks = new File(args[0], "one.bin");
        check(jks);
        check(new File(args[0], "two.bin"));
        KeyStore.Builder denied = KeyStore.Builder.newInstance(jks, new KeyStore.PasswordProtection("wrong".toCharArray()));
        for (int i = 0; i < 2; ++i) {
            try {
                denied.getKeyStore();
                throw new AssertionError();
            } catch (KeyStoreException e) {
                System.out.println(e.getMessage() + ":" + (e.getCause() instanceof IOException));
            }
        }
        try {
            KeyStore.getInstance(new File(args[0], "bad.bin"), password);
            throw new AssertionError();
        } catch (KeyStoreException e) {
            System.out.println(e.getMessage());
        }
        try {
            KeyStore.getInstance(new File(args[0]), password);
            throw new AssertionError();
        } catch (IllegalArgumentException e) {
            System.out.println("directory");
        }
    }
}
