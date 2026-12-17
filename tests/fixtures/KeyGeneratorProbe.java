import java.security.*;
import java.util.Arrays;
import java.security.spec.AlgorithmParameterSpec;
import javax.crypto.*;
import javax.crypto.spec.*;

public class KeyGeneratorProbe {
    public static final class TestSpi extends KeyGeneratorSpi {
        int n = 1;
        protected void engineInit(SecureRandom random) { n = 4; }
        protected void engineInit(AlgorithmParameterSpec params, SecureRandom random) { n = 5; }
        protected void engineInit(int bits, SecureRandom random) { n = bits / 8; }
        protected SecretKey engineGenerateKey() { return new SecretKeySpec(new byte[n], "Test"); }
    }
    public static final class TestProvider extends Provider {
        public TestProvider() {
            super("TestProvider", 1.0, "Test");
            putService(new Service(this, "KeyGenerator", "Test", TestSpi.class.getName(), null, null));
        }
    }
    static final class Bytes extends SecureRandom {
        public void nextBytes(byte[] bytes) { Arrays.fill(bytes, (byte)42); }
    }
    public static void main(String[] args) throws Exception {
        for (String name : new String[]{"AES","HmacSHA256","HmacSHA512"}) {
            KeyGenerator generator = KeyGenerator.getInstance(name);
            SecretKey key = generator.generateKey();
            System.out.println(generator.getAlgorithm() + " " + generator.getProvider().getName()
                    + " " + key.getAlgorithm() + " " + key.getEncoded().length);
        }
        KeyGenerator aes = KeyGenerator.getInstance("aes", "SunJCE");
        System.out.println(aes.getProvider() == Security.getProvider("SunJCE"));
        aes.init(192, new Bytes());
        SecretKey key = aes.generateKey();
        System.out.println(key.getEncoded().length + ":" + key.getEncoded()[0]);
        aes.init(256);
        System.out.println(aes.generateKey().getEncoded().length);
        try { aes.init(25); } catch (InvalidParameterException expected) { System.out.println("invalid"); }
        try { KeyGenerator.getInstance("unknown"); }
        catch (NoSuchAlgorithmException expected) { System.out.println("unknown"); }
        KeyGenerator test = KeyGenerator.getInstance("Test", new TestProvider());
        test.init(80);
        System.out.println(test.getProvider().getName() + ":" + test.generateKey().getEncoded().length);
        test.init(new SecureRandom());
        System.out.println(test.generateKey().getEncoded().length);
        test.init(new IvParameterSpec(new byte[8]));
        System.out.println(test.generateKey().getEncoded().length);
    }
}
