import java.security.*;
import java.security.spec.*;
import java.util.Arrays;

public class KeyProviderProbe {
    static KeyPair pair;
    public static class Generator extends KeyPairGeneratorSpi {
        public void initialize(int size, SecureRandom rng) {
            System.out.println(size + ":" + (rng != null));
        }
        public KeyPair generateKeyPair() { return pair; }
    }
    public static class Factory extends KeyFactorySpi {
        protected PublicKey engineGeneratePublic(KeySpec spec) { return pair.getPublic(); }
        protected PrivateKey engineGeneratePrivate(KeySpec spec) { return pair.getPrivate(); }
        protected Key engineTranslateKey(Key key) { return key; }
        protected <T extends KeySpec> T engineGetKeySpec(Key key, Class<T> type) {
            return type.cast(new X509EncodedKeySpec(key.getEncoded()));
        }
    }
    static class Guest extends Provider {
        Guest() {
            super("GuestKeys", "1", "Test");
            putService(new Service(this, "KeyFactory", "Example", Factory.class.getName(), null, null));
            putService(new Service(this, "KeyPairGenerator", "Example", Generator.class.getName(), null, null));
        }
    }
    public static void main(String[] args) throws Exception {
        for (String name : new String[]{"EC","RSA","DSA","DH","X25519","Ed25519"}) {
            KeyPairGenerator gen = KeyPairGenerator.getInstance(name);
            Provider p = gen.getProvider();
            KeyFactory kf = KeyFactory.getInstance(name, p);
            System.out.println(name + ":" + p.getName() + ":" + (p == kf.getProvider()));
        }
        Provider sun = Security.getProvider("SunEC");
        KeyPairGenerator generator = KeyPairGenerator.getInstance("EC", sun);
        generator.initialize(256);
        pair = generator.genKeyPair();
        X509EncodedKeySpec pub = new X509EncodedKeySpec(pair.getPublic().getEncoded());
        PKCS8EncodedKeySpec priv = new PKCS8EncodedKeySpec(pair.getPrivate().getEncoded());
        KeyFactory builtIn = KeyFactory.getInstance("EC", "SunEC");
        System.out.println(Arrays.equals(pub.getEncoded(), builtIn.generatePublic(pub).getEncoded()));
        Provider custom = new Guest();
        KeyFactory keys = KeyFactory.getInstance("Example", custom);
        System.out.println(keys.getProvider() == custom);
        System.out.println(keys.generatePrivate(priv) == pair.getPrivate());
        System.out.println(keys.generatePublic(pub) == pair.getPublic());
        System.out.println(keys.translateKey(pair.getPrivate()) == pair.getPrivate());
        System.out.println(Arrays.equals(pub.getEncoded(), keys.getKeySpec(pair.getPublic(), X509EncodedKeySpec.class).getEncoded()));
        Security.addProvider(custom);
        try {
            KeyPairGenerator g = KeyPairGenerator.getInstance("Example", custom.getName());
            g.initialize(256);
            System.out.println(g.genKeyPair() == pair);
            Security.removeProvider(custom.getName());
            System.out.println(g.getProvider() == custom);
        } finally {
            Security.removeProvider(custom.getName());
        }
        try {
            KeyFactory.getInstance("RSA", sun);
            throw new AssertionError();
        } catch (NoSuchAlgorithmException expected) {
            System.out.println("wrong provider");
        }
    }
}
