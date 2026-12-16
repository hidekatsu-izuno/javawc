import java.math.BigInteger;
import java.security.KeyFactory;
import java.security.KeyPair;
import java.security.KeyPairGenerator;
import java.security.spec.PKCS8EncodedKeySpec;
import java.security.spec.X509EncodedKeySpec;
import java.util.Arrays;
import javax.crypto.SecretKey;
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

    private static final class FixedRandom extends java.security.SecureRandom {
        int calls;
        public void nextBytes(byte[] b) {
            Arrays.fill(b, (byte) (calls++ == 0 ? 0 : 0x55));
        }
    }

    private static void verifyPair(KeyPair pair, KeyFactory factory) throws Exception {
        DHPublicKey y = (DHPublicKey) pair.getPublic();
        DHPrivateKey x = (DHPrivateKey) pair.getPrivate();
        DHParameterSpec params = x.getParams();
        System.out.println("pair " + params.getP().bitLength() + "/" + params.getL()
            + "/" + y.getParams().getL() + "/" + x.getX().bitLength()
            + "/" + params.getG().modPow(x.getX(), params.getP()).equals(y.getY()));
        DHPrivateKey decodedX = (DHPrivateKey) factory.generatePrivate(new PKCS8EncodedKeySpec(x.getEncoded()));
        DHPublicKey decodedY = (DHPublicKey) factory.generatePublic(new X509EncodedKeySpec(y.getEncoded()));
        System.out.println("decoded " + decodedX.getParams().getL() + "/" + decodedY.getParams().getL()
            + "/" + x.getX().equals(decodedX.getX()) + "/" + y.getY().equals(decodedY.getY()));
    }

    private static void parameters() throws Exception {
        KeyPairGenerator gen = KeyPairGenerator.getInstance("DH");
        KeyFactory factory = KeyFactory.getInstance("DiffieHellman");
        verifyPair(gen.generateKeyPair(), factory);
        for (int size : new int[]{512, 768, 1024, 1536, 2048, 3072, 4096, 6144, 8192}) {
            gen.initialize(size);
            KeyPair pair = gen.generateKeyPair();
            verifyPair(pair, factory);
            DHParameterSpec original = ((DHPrivateKey)pair.getPrivate()).getParams();
            BigInteger p = original.getP();
            BigInteger g = BigInteger.valueOf(5);
            gen.initialize(new DHParameterSpec(p, g));
            verifyPair(gen.genKeyPair(), factory);
            if (size != 2048) continue;
            FixedRandom random = new FixedRandom();
            gen.initialize(new DHParameterSpec(p, g, 225), random);
            KeyPair custom = gen.generateKeyPair();
            verifyPair(custom, factory);
            DHParameterSpec actual = ((DHPublicKey) custom.getPublic()).getParams();
            System.out.println("explicit " + actual.getG().equals(g) + "/" + actual.getP().equals(p)
                + "/" + random.calls);
            gen.initialize(new DHParameterSpec(p, g, 256));
            verifyPair(gen.generateKeyPair(), factory);
            for (DHParameterSpec bad : new DHParameterSpec[]{
                    new DHParameterSpec(p, g, -1), new DHParameterSpec(p, g, 2049),
                    new DHParameterSpec(BigInteger.valueOf(23), g),
                    new DHParameterSpec(p.shiftRight(1), g)}) {
                try {
                    gen.initialize(bad);
                    System.out.println("accepted");
                } catch (java.security.InvalidAlgorithmParameterException e) {
                    System.out.println(e.getClass().getSimpleName());
                }
            }
        }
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

    private static void passwordFactory(String name) throws Exception {
        SecretKeyFactory factory;
        try {
            factory = SecretKeyFactory.getInstance(name);
        } catch (java.security.NoSuchAlgorithmException e) {
            System.out.println("unavailable " + name);
            return;
        }
        PBEKeySpec input = new PBEKeySpec("text".toCharArray(), new byte[]{1,2,3,4}, 4, 81);
        SecretKey key = factory.generateSecret(input);
        byte[] bytes = key.getEncoded();
        bytes[0] = 0;
        input.clearPassword();
        System.out.println(factory.getAlgorithm() + "/" + key.getAlgorithm() + "/" + key.getFormat()
            + "/" + (key instanceof PBEKey) + "/" + Arrays.toString(key.getEncoded()));
        PBEKeySpec spec = (PBEKeySpec) factory.getKeySpec(key, PBEKeySpec.class);
        System.out.println(new String(spec.getPassword()) + "/" + spec.getIterationCount()
            + "/" + spec.getKeyLength() + "/" + Arrays.toString(spec.getSalt()));
        System.out.println(factory.translateKey(key) == key);
        if (!(key instanceof PBEKey)) {
            SecretKey other = factory.translateKey(new SecretKeySpec(key.getEncoded(), key.getAlgorithm()));
            System.out.println(other.getAlgorithm() + "/" + Arrays.toString(other.getEncoded()));
        }
    }

    private static final class ExternalKey implements PBEKey {
        public String getAlgorithm() { return "pbkdf2WithHmacSHA256"; }
        public String getFormat() { return "RAW"; }
        public byte[] getEncoded() { return new byte[16]; }
        public byte[] getSalt() { return new byte[]{1, 2, 3}; }
        public int getIterationCount() { return 12; }
        public char[] getPassword() { return "hello".toCharArray(); }
    }

    private static void passwordFactories() throws Exception {
        SecretKeyFactory pbkdf = SecretKeyFactory.getInstance("PBKDF2WithHmacSHA256");
        PBEKey external = new ExternalKey();
        PBEKeySpec recovered = (PBEKeySpec) pbkdf.getKeySpec(external, PBEKeySpec.class);
        System.out.println("external " + recovered.getKeyLength() + "/" + new String(recovered.getPassword()));
        SecretKey translated = pbkdf.translateKey(external);
        System.out.println(Arrays.toString(translated.getEncoded()));
        try { SecretKeyFactory.getInstance("PBKDF2WithHmacSHA1").translateKey(translated); }
        catch (java.security.InvalidKeyException e) { System.out.println(e.getClass().getSimpleName()); }
        for (String name : new String[]{"1.2.840.113549.1.5.3", "OID.1.2.840.113549.1.12.1.1",
                "1.2.840.113549.1.12.1.2", "1.2.840.113549.1.12.1.3",
                "1.2.840.113549.1.12.1.5", "1.2.840.113549.1.12.1.6", "PBE", "pbeWithMD5AndDES", "PBEWithMD5AndTripleDES",
                "PBEWithSHA1AndDESede", "PBEWithSHA1AndRC2_40", "PBEWithSHA1AndRC2_128",
                "PBEWithSHA1AndRC4_40", "PBEWithSHA1AndRC4_128",
                "pbkdf2withhmacsha1", "1.2.840.113549.1.5.12",
                "PBKDF2WithHmacSHA512/224", "PBKDF2WithHmacSHA512/256"}) {
            passwordFactory(name);
        }
        for (String sha : new String[]{"1","224","256","384","512","512/224","512/256"}) {
            passwordFactory("PBEWithHmacSHA" + sha + "AndAES_128");
            passwordFactory("PBEWithHmacSHA" + sha + "AndAES_256");
        }
        SecretKeyFactory factory = SecretKeyFactory.getInstance("PBEWithMD5AndDES", "SunJCE");
        for (String password : new String[]{"", "\0", "x\0", "café", "a\ud800"}) {
            try {
                SecretKey key = factory.generateSecret(new PBEKeySpec(password.toCharArray()));
                PBEKeySpec spec = (PBEKeySpec) factory.getKeySpec(key, PBEKeySpec.class);
                System.out.println(Arrays.toString(key.getEncoded()) + "/" + Arrays.toString(spec.getPassword()));
            } catch (java.security.spec.InvalidKeySpecException e) {
                System.out.println(e.getMessage());
            }
        }
    }

    private static void des() throws Exception {
        byte[] source = new byte[27];
        for (int i = 0; i < source.length; i++) source[i] = (byte)(i * 17);
        DESKeySpec single = new DESKeySpec(source, 1);
        DESedeKeySpec triple = new DESedeKeySpec(source, 2);
        source[2] = 42;
        single.getKey()[0] = 0;
        triple.getKey()[0] = 0;
        System.out.println(Arrays.toString(single.getKey()));
        System.out.println(Arrays.toString(triple.getKey()));
        for (String name : new String[]{"DES","DESede","TripleDES"}) {
            SecretKeyFactory f = SecretKeyFactory.getInstance(name);
            boolean one = name.equals("DES");
            SecretKey key = f.generateSecret(one ? single : triple);
            byte[] data = key.getEncoded();
            System.out.println(key.getAlgorithm() + "/" + key.getFormat() + "/" + Arrays.toString(data));
            System.out.println(one ? DESKeySpec.isParityAdjusted(data, 0) : DESedeKeySpec.isParityAdjusted(data, 0));
            System.out.println(f.translateKey(key) == key);
            SecretKeySpec generic = new SecretKeySpec(source, key.getAlgorithm());
            SecretKey translated = f.translateKey(generic);
            System.out.println(Arrays.toString(translated.getEncoded()));
            try {
                System.out.println(Arrays.toString(f.generateSecret(generic).getEncoded()));
            } catch (java.security.spec.InvalidKeySpecException e) {
                System.out.println(e.getClass().getSimpleName());
            }
            byte[] original = one ? ((DESKeySpec)f.getKeySpec(generic, DESKeySpec.class)).getKey()
                : ((DESedeKeySpec)f.getKeySpec(generic, DESedeKeySpec.class)).getKey();
            System.out.println(Arrays.toString(original));
        }
        byte[] weak = new byte[9];
        Arrays.fill(weak, (byte)1);
        System.out.println(DESKeySpec.isWeak(weak,1) + "/" + DESKeySpec.isParityAdjusted(weak,1));
        weak[1] = 0;
        System.out.println(DESKeySpec.isWeak(weak,1) + "/" + DESKeySpec.isParityAdjusted(weak,1));
        try { new DESedeKeySpec(weak); }
        catch (java.security.InvalidKeyException e) { System.out.println(e.getMessage()); }
        try { DESKeySpec.isWeak(null, 0); }
        catch (java.security.InvalidKeyException e) { System.out.println(e.getMessage()); }
    }

    public static void main(String[] args) throws Exception {
        dh();
        parameters();
        password();
        passwordFactories();
        des();
    }
}
