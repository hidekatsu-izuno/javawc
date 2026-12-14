import java.math.BigInteger;
import java.security.KeyFactory;
import java.security.KeyPair;
import java.security.KeyPairGenerator;
import java.security.spec.PKCS8EncodedKeySpec;
import java.security.spec.X509EncodedKeySpec;
import java.util.Arrays;
import javax.crypto.SecretKeyFactory;
import javax.crypto.interfaces.*;
import javax.crypto.spec.*;

public final class CryptoKeyFactoryProbe {
    private static void dh() throws Exception {
        KeyPairGenerator gen = KeyPairGenerator.getInstance("DiffieHellman", "SunJCE");
        gen.initialize(2048);
        KeyPair pair = gen.generateKeyPair();
        DHPublicKey pub = (DHPublicKey) pair.getPublic();
        DHPrivateKey priv = (DHPrivateKey) pair.getPrivate();
        DHKey dh = priv;
        DHParameterSpec params = dh.getParams();
        BigInteger p = params.getP();
        BigInteger g = params.getG();
        System.out.println(p.bitLength());
        System.out.println(pub.getParams().getP().equals(p));
        System.out.println(g.modPow(priv.getX(), p).equals(pub.getY()));
        System.out.println(pub.getAlgorithm() + "/" + pub.getFormat());
        System.out.println(priv.getAlgorithm() + "/" + priv.getFormat());
        KeyFactory factory = KeyFactory.getInstance("DH", "SunJCE");
        DHPrivateKeySpec xs = factory.getKeySpec(priv, DHPrivateKeySpec.class);
        DHPublicKeySpec ys = factory.getKeySpec(pub, DHPublicKeySpec.class);
        System.out.println(xs.getP().equals(p) && ys.getG().equals(g));
        DHPrivateKey x = (DHPrivateKey) factory.generatePrivate(xs);
        DHPublicKey y = (DHPublicKey) factory.generatePublic(ys);
        System.out.println(x.getX().equals(priv.getX()) && y.getY().equals(pub.getY()));
        x = (DHPrivateKey) factory.generatePrivate(new PKCS8EncodedKeySpec(x.getEncoded()));
        y = (DHPublicKey) factory.generatePublic(new X509EncodedKeySpec(y.getEncoded()));
        System.out.println(x.getX().equals(priv.getX()) && y.getY().equals(pub.getY()));
        System.out.println(((DHPublicKey) factory.translateKey(y)).getY().equals(pub.getY()));
        DHGenParameterSpec sizes = new DHGenParameterSpec(2048, 256);
        DHParameterSpec explicit = new DHParameterSpec(p, g, sizes.getExponentSize());
        System.out.println(sizes.getPrimeSize() + "/" + explicit.getL());
    }

    private static void password() throws Exception {
        char[] password = "café".toCharArray();
        byte[] salt = {1,2,3,4,5,6,7,8};
        PBEKeySpec spec = new PBEKeySpec(password, salt, 12, 128);
        PBEParameterSpec params = new PBEParameterSpec(salt, 12);
        salt[0] = 0;
        password[0] = 'b';
        System.out.println(params.getSalt()[0] + "/" + params.getIterationCount());
        System.out.println(spec.getPassword()[0]);
        for (String digest : new String[]{"SHA1", "SHA224", "SHA256", "SHA384", "SHA512"}) {
            SecretKeyFactory factory = SecretKeyFactory.getInstance("PBKDF2WithHmac" + digest, "SunJCE");
            PBEKey key = (PBEKey) factory.generateSecret(spec);
            System.out.println(key.getAlgorithm() + "/" + key.getFormat());
            key.getSalt()[0] = 42;
            key.getPassword()[0] = 'a';
            key.getEncoded()[0] = 0;
            System.out.println(key.getSalt()[0] + "/" + key.getIterationCount());
            System.out.println(new String(key.getPassword()));
            System.out.println(Arrays.toString(key.getEncoded()));
            PBEKeySpec copy = (PBEKeySpec) factory.getKeySpec(key, PBEKeySpec.class);
            System.out.println(copy.getKeyLength() + "/" + new String(copy.getPassword()));
        }
        spec.clearPassword();
        spec.clearPassword();
        try { spec.getPassword(); } catch (IllegalStateException e) { System.out.println(e.getMessage()); }
        System.out.println(new PBEKeySpec(null).getPassword().length);
        try { new PBEKeySpec(password, salt, 0); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
    }

    public static void main(String[] args) throws Exception {
        dh();
        password();
    }
}
