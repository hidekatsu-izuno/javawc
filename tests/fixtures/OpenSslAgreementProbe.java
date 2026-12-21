import java.security.*;
import java.util.Arrays;
import javax.crypto.*;

public class OpenSslAgreementProbe {
    static void check(String keys, String algorithm, int size) throws Exception {
        KeyPairGenerator generator = KeyPairGenerator.getInstance(keys);
        if (size != 0) generator.initialize(size);
        KeyPair a = generator.generateKeyPair();
        KeyPair b = generator.generateKeyPair();
        KeyAgreement left = KeyAgreement.getInstance(algorithm);
        Provider provider = left.getProvider();
        KeyAgreement right = KeyAgreement.getInstance(algorithm, provider.getName());
        System.out.println(algorithm + ":" + provider.getName() + ":" +
                (KeyAgreement.getInstance(algorithm, provider).getProvider() == provider));
        left.init(a.getPrivate());
        right.init(b.getPrivate());
        if (left.doPhase(b.getPublic(), true) != null) throw new AssertionError();
        right.doPhase(a.getPublic(), true);
        byte[] secret = left.generateSecret();
        byte[] out = new byte[secret.length + 3];
        try {
            right.generateSecret(out, 4);
            throw new AssertionError();
        } catch (ShortBufferException expected) {
            System.out.println("short");
        }
        int written = right.generateSecret(out, 2);
        if (written != secret.length || !Arrays.equals(secret, Arrays.copyOfRange(out, 2, written+2)))
            throw new AssertionError();
        System.out.println(written);
        try {
            left.generateSecret();
            throw new AssertionError();
        } catch (IllegalStateException expected) {
            System.out.println("consumed");
        }
        left.doPhase(b.getPublic(), true);
        System.out.println(Arrays.equals(secret, left.generateSecret()));
        left.doPhase(b.getPublic(), true);
        System.out.println(Arrays.equals(secret, left.generateSecret("Generic").getEncoded()));
        left.doPhase(b.getPublic(), true);
        int from = 0;
        if (keys.equals("DH")) {
            while (from < secret.length - 1 && secret[from] == 0) from++;
        }
        System.out.println(Arrays.equals(Arrays.copyOfRange(secret, from, secret.length),
                left.generateSecret("TlsPremasterSecret").getEncoded()));
        try {
            left.init(a.getPublic());
            throw new AssertionError();
        } catch (InvalidKeyException expected) {
            System.out.println("invalid");
        }
    }

    public static void main(String[] args) throws Exception {
        check("EC", "ECDH", 256);
        check("X25519", "X25519", 0);
        check("X448", "X448", 0);
        check("X25519", "XDH", 0);
        check("DH", "DH", 2048);
    }
}
