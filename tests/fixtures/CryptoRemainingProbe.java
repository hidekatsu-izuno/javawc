import java.io.Serializable;
import java.nio.ByteBuffer;
import java.security.*;
import java.security.cert.Certificate;
import java.security.spec.*;
import java.util.Arrays;
import javax.crypto.*;
import javax.crypto.spec.*;

public final class CryptoRemainingProbe {
    public static final class ProbeProvider extends Provider {
        public ProbeProvider() {
            super("RemJCE", "1.0", "remaining javax.crypto tests");
            putService(new Service(this, "Cipher", "Xor", XorCipherSpi.class.getName(), null, null));
            putService(new Service(this, "Mac", "XorMac", CloneableMacSpi.class.getName(), null, null));
            putService(new Service(this, "Mac", "NoCloneMac", NonCloneableMacSpi.class.getName(), null, null));
            putService(new Service(this, "SecretKeyFactory", "XorSKF", XorSecretKeyFactorySpi.class.getName(), null, null));
            putService(new Service(this, "KDF", "XorKDF", XorKdfSpi.class.getName(), null, null));
            putService(new Service(this, "KEM", "XorKEM", XorKemSpi.class.getName(), null, null));
        }
    }

    public static final class DirectCipher extends Cipher {
        public DirectCipher(CipherSpi spi, Provider provider, String transformation) {
            super(spi, provider, transformation);
        }
    }

    public static final class DirectMac extends Mac {
        public DirectMac(MacSpi spi, Provider provider, String algorithm) {
            super(spi, provider, algorithm);
        }
    }

    public static final class DirectSecretKeyFactory extends SecretKeyFactory {
        public DirectSecretKeyFactory(SecretKeyFactorySpi spi, Provider provider, String algorithm) {
            super(spi, provider, algorithm);
        }
    }

    public static final class SubSealedObject extends SealedObject {
        public SubSealedObject(SealedObject so) {
            super(so);
        }
        public boolean hasEncodedParams() {
            return this.encodedParams != null && this.encodedParams.length > 0;
        }
    }

    public static final class XorCipherSpi extends CipherSpi {
        private byte mask;
        private String mode = "NONE";
        private String padding = "NONE";

        public XorCipherSpi() {}

        @Override
        protected void engineSetMode(String mode) throws NoSuchAlgorithmException {
            if ("BAD".equals(mode)) throw new NoSuchAlgorithmException(mode);
            this.mode = mode;
        }

        @Override
        protected void engineSetPadding(String padding) throws NoSuchPaddingException {
            if ("BAD".equals(padding)) throw new NoSuchPaddingException(padding);
            this.padding = padding;
        }

        @Override
        protected int engineGetBlockSize() {
            return 1;
        }

        @Override
        protected int engineGetOutputSize(int inputLen) {
            return inputLen;
        }

        @Override
        protected byte[] engineGetIV() {
            return new byte[]{mask};
        }

        @Override
        protected AlgorithmParameters engineGetParameters() {
            return null;
        }

        @Override
        protected void engineInit(int opmode, Key key, SecureRandom random) throws InvalidKeyException {
            if (key == null || key.getEncoded() == null || key.getEncoded().length == 0) {
                throw new InvalidKeyException("empty key");
            }
            this.mask = key.getEncoded()[0];
        }

        @Override
        protected void engineInit(int opmode, Key key, AlgorithmParameterSpec params, SecureRandom random)
                throws InvalidKeyException, InvalidAlgorithmParameterException {
            engineInit(opmode, key, random);
        }

        @Override
        protected void engineInit(int opmode, Key key, AlgorithmParameters params, SecureRandom random)
                throws InvalidKeyException, InvalidAlgorithmParameterException {
            engineInit(opmode, key, random);
        }

        @Override
        protected byte[] engineUpdate(byte[] input, int inputOffset, int inputLen) {
            byte[] out = new byte[inputLen];
            for (int i = 0; i < inputLen; i++) {
                out[i] = (byte) (input[inputOffset + i] ^ mask);
            }
            return out;
        }

        @Override
        protected int engineUpdate(byte[] input, int inputOffset, int inputLen, byte[] output, int outputOffset)
                throws ShortBufferException {
            if (output.length - outputOffset < inputLen) {
                throw new ShortBufferException();
            }
            for (int i = 0; i < inputLen; i++) {
                output[outputOffset + i] = (byte) (input[inputOffset + i] ^ mask);
            }
            return inputLen;
        }

        @Override
        protected byte[] engineDoFinal(byte[] input, int inputOffset, int inputLen)
                throws IllegalBlockSizeException, BadPaddingException {
            if (input == null || inputLen == 0) return new byte[0];
            return engineUpdate(input, inputOffset, inputLen);
        }

        @Override
        protected int engineDoFinal(byte[] input, int inputOffset, int inputLen, byte[] output, int outputOffset)
                throws ShortBufferException, IllegalBlockSizeException, BadPaddingException {
            if (input == null || inputLen == 0) return 0;
            return engineUpdate(input, inputOffset, inputLen, output, outputOffset);
        }

        String summary() {
            return mode + "/" + padding;
        }
    }

    public static final class CloneableMacSpi extends MacSpi implements Cloneable {
        private byte acc;
        private byte keyByte;

        public CloneableMacSpi() {}

        @Override
        protected int engineGetMacLength() {
            return 2;
        }

        @Override
        protected void engineInit(Key key, AlgorithmParameterSpec params) throws InvalidKeyException {
            if (key == null) throw new InvalidKeyException();
            this.keyByte = key.getEncoded()[0];
            this.acc = this.keyByte;
        }

        @Override
        protected void engineUpdate(byte input) {
            this.acc ^= input;
        }

        @Override
        protected void engineUpdate(byte[] input, int offset, int len) {
            for (int i = 0; i < len; i++) {
                this.acc ^= input[offset + i];
            }
        }

        @Override
        protected byte[] engineDoFinal() {
            byte[] out = new byte[]{acc, (byte) (acc ^ 0x55)};
            engineReset();
            return out;
        }

        @Override
        protected void engineReset() {
            this.acc = this.keyByte;
        }
    }

    public static final class NonCloneableMacSpi extends MacSpi {
        public NonCloneableMacSpi() {}

        @Override
        protected int engineGetMacLength() { return 1; }

        @Override
        protected void engineInit(Key key, AlgorithmParameterSpec params) {}

        @Override
        protected void engineUpdate(byte input) {}

        @Override
        protected void engineUpdate(byte[] input, int offset, int len) {}

        @Override
        protected byte[] engineDoFinal() { return new byte[]{1}; }

        @Override
        protected void engineReset() {}
    }

    public static final class XorSecretKeyFactorySpi extends SecretKeyFactorySpi {
        public XorSecretKeyFactorySpi() {}

        @Override
        protected SecretKey engineGenerateSecret(KeySpec keySpec) throws InvalidKeySpecException {
            if (!(keySpec instanceof SecretKeySpec s)) throw new InvalidKeySpecException();
            byte[] raw = s.getEncoded();
            for (int i = 0; i < raw.length; i++) raw[i] ^= 0x11;
            return new SecretKeySpec(raw, "Xor");
        }

        @Override
        protected KeySpec engineGetKeySpec(SecretKey key, Class<?> keySpec) throws InvalidKeySpecException {
            if (keySpec != SecretKeySpec.class) throw new InvalidKeySpecException();
            return new SecretKeySpec(key.getEncoded(), key.getAlgorithm());
        }

        @Override
        protected SecretKey engineTranslateKey(SecretKey key) throws InvalidKeyException {
            if (key == null) throw new InvalidKeyException();
            return new SecretKeySpec(key.getEncoded(), "Xor");
        }
    }

    public record ProbeKdfParams(int tag) implements KDFParameters {}
    public record ProbeDeriveSpec(int length, byte seed) implements AlgorithmParameterSpec {}

    public static final class XorKdfSpi extends KDFSpi {
        private final KDFParameters params;

        public XorKdfSpi(KDFParameters params) throws InvalidAlgorithmParameterException {
            super(params);
            if (params instanceof ProbeKdfParams p && p.tag() < 0) {
                throw new InvalidAlgorithmParameterException("negative tag");
            }
            this.params = params;
        }

        @Override
        protected KDFParameters engineGetParameters() {
            return params;
        }

        @Override
        protected SecretKey engineDeriveKey(String alg, AlgorithmParameterSpec derivationSpec)
                throws InvalidAlgorithmParameterException {
            return new SecretKeySpec(engineDeriveData(derivationSpec), alg);
        }

        @Override
        protected byte[] engineDeriveData(AlgorithmParameterSpec derivationSpec)
                throws InvalidAlgorithmParameterException {
            if (!(derivationSpec instanceof ProbeDeriveSpec spec)) {
                throw new InvalidAlgorithmParameterException("bad spec");
            }
            int tag = (params instanceof ProbeKdfParams p) ? p.tag() : 0;
            byte[] out = new byte[spec.length()];
            for (int i = 0; i < out.length; i++) {
                out[i] = (byte) (spec.seed() + tag + i);
            }
            return out;
        }
    }

    public static final class XorKemSpi implements KEMSpi {
        public XorKemSpi() {}

        @Override
        public EncapsulatorSpi engineNewEncapsulator(PublicKey pk, AlgorithmParameterSpec spec, SecureRandom sr) {
            return new EncapsulatorSpi() {
                @Override
                public KEM.Encapsulated engineEncapsulate(int from, int to, String algorithm) {
                    byte[] full = new byte[]{10, 20, 30, 40, 50, 60, 70, 80};
                    byte[] slice = Arrays.copyOfRange(full, from, to);
                    return new KEM.Encapsulated(new SecretKeySpec(slice, algorithm), new byte[]{1, 2, 3, 4}, null);
                }
                @Override
                public int engineSecretSize() { return 8; }
                @Override
                public int engineEncapsulationSize() { return 4; }
            };
        }

        @Override
        public DecapsulatorSpi engineNewDecapsulator(PrivateKey sk, AlgorithmParameterSpec spec) {
            return new DecapsulatorSpi() {
                @Override
                public SecretKey engineDecapsulate(byte[] encapsulation, int from, int to, String algorithm)
                        throws DecapsulateException {
                    if (encapsulation.length != 4) throw new DecapsulateException("bad len");
                    byte[] full = new byte[]{10, 20, 30, 40, 50, 60, 70, 80};
                    return new SecretKeySpec(Arrays.copyOfRange(full, from, to), algorithm);
                }
                @Override
                public int engineSecretSize() { return 8; }
                @Override
                public int engineEncapsulationSize() { return 4; }
            };
        }
    }

    public static final class StubCert extends Certificate {
        private final PublicKey key;
        public StubCert(PublicKey key) {
            super("STUB");
            this.key = key;
        }
        @Override public byte[] getEncoded() { return new byte[0]; }
        @Override public void verify(PublicKey key) {}
        @Override public void verify(PublicKey key, String sigProvider) {}
        @Override public String toString() { return "StubCert"; }
        @Override public PublicKey getPublicKey() { return key; }
    }

    public static final class Payload implements Serializable {
        private static final long serialVersionUID = 1L;
        public final String text;
        public final int value;
        public Payload(String text, int value) {
            this.text = text;
            this.value = value;
        }
    }

    public static void main(String[] args) throws Exception {
        ProbeProvider provider = new ProbeProvider();
        Security.addProvider(provider);
        try {
            testCipher(provider);
            testMac(provider);
            testSecretKeyFactory(provider);
            testSealedObject();
            testEncryptedPrivateKeyInfo();
            testKdf(provider);
            testKem(provider);
        } finally {
            Security.removeProvider("RemJCE");
        }
    }

    private static void testCipher(Provider provider) throws Exception {
        Cipher aes = Cipher.getInstance("AES");
        System.out.println("cipher.str0=" + aes);
        System.out.println("cipher.repeat=" + aes);
        Cipher selected = Cipher.getInstance("AES");
        selected.getProvider();
        System.out.println("cipher.selected=" + selected);
        System.out.println("cipher.explicit=" + Cipher.getInstance("AES", "SunJCE"));
        Cipher size = Cipher.getInstance("AES");
        size.getBlockSize();
        System.out.println("cipher.block=" + size);
        SecretKey aesKey = new SecretKeySpec(new byte[16], "AES");
        aes.init(Cipher.ENCRYPT_MODE, aesKey);
        System.out.println("cipher.str1=" + aes);
        aes.init(Cipher.DECRYPT_MODE, aesKey);
        System.out.println("cipher.str2=" + aes);
        aes.init(Cipher.WRAP_MODE, aesKey);
        System.out.println("cipher.str3=" + aes);
        aes.init(Cipher.UNWRAP_MODE, aesKey);
        System.out.println("cipher.str4=" + aes);
        System.out.println("cipher.null=" + new NullCipher());

        // Custom CipherSpi via provider (exact + alg/mode/padding) and direct subclass
        Cipher c1 = Cipher.getInstance("Xor/ECB/NoPadding", provider);
        System.out.println("cipher.custom.prov=" + (c1.getProvider() == provider) + ":" + c1.getAlgorithm());
        SecretKey xorKey = new SecretKeySpec(new byte[]{0x2A}, "Xor");
        c1.init(Cipher.ENCRYPT_MODE, xorKey);
        System.out.println("cipher.custom.str=" + c1);
        ByteBuffer in = ByteBuffer.wrap(new byte[]{1, 2, 3, 4});
        ByteBuffer out = ByteBuffer.allocate(8);
        int n = c1.doFinal(in, out);
        out.flip();
        byte[] enc = new byte[n];
        out.get(enc);
        System.out.println("cipher.bb=" + n + ":" + Arrays.toString(enc));
        System.out.println("cipher.dec=" + Arrays.toString(c1.doFinal(enc)));

        try {
            c1.updateAAD(new byte[]{1});
        } catch (UnsupportedOperationException ok) {
            System.out.println("cipher.aad.uoe");
        }
        c1.init(Cipher.WRAP_MODE, xorKey);
        try {
            c1.wrap(xorKey);
        } catch (UnsupportedOperationException ok) {
            System.out.println("cipher.wrap.uoe");
        }

        // Direct protected constructor + Cipher.init(int, Certificate[, SecureRandom])
        KeyPairGenerator kpg = KeyPairGenerator.getInstance("RSA");
        kpg.initialize(2048);
        KeyPair kp = kpg.generateKeyPair();
        XorCipherSpi rawSpi = new XorCipherSpi();
        Cipher direct = new DirectCipher(rawSpi, provider, "Xor");
        direct.init(Cipher.ENCRYPT_MODE, new StubCert(kp.getPublic()));
        System.out.println("cipher.cert1=" + direct.getIV().length);
        direct.init(Cipher.ENCRYPT_MODE, new StubCert(kp.getPublic()), new SecureRandom());
        System.out.println("cipher.cert2=" + direct.getBlockSize() + ":" + direct.getOutputSize(5));
    }

    private static void testMac(Provider provider) throws Exception {
        SecretKey key = new SecretKeySpec(new byte[]{0x0F}, "XorMac");
        Mac m1 = Mac.getInstance("XorMac", provider);
        System.out.println("mac.cloneable=" + (m1 instanceof Cloneable) + ":" + (m1.getProvider() == provider));
        m1.init(key);
        m1.update(ByteBuffer.wrap(new byte[]{1, 2}));
        Mac m2 = (Mac) m1.clone();
        m1.update((byte) 3);
        m2.update((byte) 4);
        System.out.println("mac.cloned=" + Arrays.toString(m1.doFinal()) + ":" + Arrays.toString(m2.doFinal()));

        Mac nc = Mac.getInstance("NoCloneMac", "RemJCE");
        nc.init(key);
        try {
            nc.clone();
        } catch (CloneNotSupportedException ok) {
            System.out.println("mac.noclone");
        }

        Mac direct = new DirectMac(new CloneableMacSpi(), provider, "DirectMac");
        direct.init(key);
        System.out.println("mac.direct=" + direct.getAlgorithm() + ":" + direct.getMacLength());

        // Native SunJCE Mac.clone() after init
        Mac hmac = Mac.getInstance("HmacSHA256");
        hmac.init(new SecretKeySpec("secret".getBytes(), "HmacSHA256"));
        Mac hmacCopy = (Mac) hmac.clone();
        System.out.println("mac.sun.clone=" + Arrays.equals(hmac.doFinal("abc".getBytes()), hmacCopy.doFinal("abc".getBytes())));
    }

    private static void testSecretKeyFactory(Provider provider) throws Exception {
        SecretKeyFactory skf = SecretKeyFactory.getInstance("XorSKF", provider);
        System.out.println("skf.info=" + skf.getAlgorithm() + ":" + (skf.getProvider() == provider));
        SecretKey generated = skf.generateSecret(new SecretKeySpec(new byte[]{1, 2}, "Xor"));
        System.out.println("skf.gen=" + Arrays.toString(generated.getEncoded()));
        SecretKeySpec back = (SecretKeySpec) skf.getKeySpec(generated, SecretKeySpec.class);
        System.out.println("skf.spec=" + Arrays.toString(back.getEncoded()));
        SecretKey translated = skf.translateKey(generated);
        System.out.println("skf.trans=" + Arrays.equals(generated.getEncoded(), translated.getEncoded()));

        SecretKeyFactory direct = new DirectSecretKeyFactory(new XorSecretKeyFactorySpi(), provider, "DirectSKF");
        System.out.println("skf.direct=" + direct.getAlgorithm() + ":" + (direct.getProvider() == provider));
    }

    private static void testSealedObject() throws Exception {
        SecretKey key = new SecretKeySpec(new byte[]{1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16}, "AES");
        byte[] iv = new byte[]{10,11,12,13,14,15,16,17,18,19,20,21};
        Cipher enc = Cipher.getInstance("AES/GCM/NoPadding");
        enc.init(Cipher.ENCRYPT_MODE, key, new GCMParameterSpec(128, iv));
        SealedObject sealed = new SealedObject(new Payload("secret-msg", 42), enc);
        System.out.println("sealed.alg=" + sealed.getAlgorithm());

        Payload p1 = (Payload) sealed.getObject(key);
        Payload p2 = (Payload) sealed.getObject(key, "SunJCE");
        Cipher dec = Cipher.getInstance("AES/GCM/NoPadding");
        dec.init(Cipher.DECRYPT_MODE, key, new GCMParameterSpec(128, iv));
        Payload p3 = (Payload) sealed.getObject(dec);
        System.out.println("sealed.vals=" + p1.text + "/" + p1.value + ":" + p2.text + ":" + p3.text);

        SubSealedObject copy = new SubSealedObject(sealed);
        System.out.println("sealed.copy=" + copy.hasEncodedParams() + ":" + ((Payload) copy.getObject(key)).value);

        SealedObject nullSealed = new SealedObject("plain", new NullCipher());
        System.out.println("sealed.null=" + nullSealed.getObject(new NullCipher()));
    }

    private static void testEncryptedPrivateKeyInfo() throws Exception {
        EncryptedPrivateKeyInfo e1 = new EncryptedPrivateKeyInfo("PBEWithMD5AndDES", new byte[]{1, 2, 3, 4});
        byte[] der = e1.getEncoded();
        EncryptedPrivateKeyInfo e2 = new EncryptedPrivateKeyInfo(der);
        System.out.println("epki.rt=" + e2.getAlgName() + ":" + Arrays.toString(e2.getEncryptedData()));

        AlgorithmParameters aesParams = AlgorithmParameters.getInstance("AES");
        aesParams.init(new IvParameterSpec(new byte[16]));
        EncryptedPrivateKeyInfo e3 = new EncryptedPrivateKeyInfo(aesParams, new byte[]{5, 6, 7, 8});
        EncryptedPrivateKeyInfo e4 = new EncryptedPrivateKeyInfo(e3.getEncoded());
        System.out.println("epki.params=" + e4.getAlgName() + ":" + (e4.getAlgParameters() != null));

        // Encrypt & decrypt a real RSA PrivateKey using AES + getKeySpec overloads
        KeyPairGenerator kpg = KeyPairGenerator.getInstance("RSA");
        kpg.initialize(2048);
        PrivateKey priv = kpg.generateKeyPair().getPrivate();
        SecretKey aesKey = new SecretKeySpec(new byte[16], "AES");

        Cipher enc = Cipher.getInstance("AES");
        enc.init(Cipher.ENCRYPT_MODE, aesKey);
        EncryptedPrivateKeyInfo epki = new EncryptedPrivateKeyInfo("AES", enc.doFinal(priv.getEncoded()));
        Cipher dec = Cipher.getInstance("AES");
        dec.init(Cipher.DECRYPT_MODE, aesKey);
        PKCS8EncodedKeySpec spec1 = epki.getKeySpec(dec);
        PKCS8EncodedKeySpec spec2 = epki.getKeySpec(aesKey);
        PKCS8EncodedKeySpec spec3 = epki.getKeySpec(aesKey, "SunJCE");
        PKCS8EncodedKeySpec spec4 = epki.getKeySpec(aesKey, Security.getProvider("SunJCE"));
        System.out.println("epki.specs=" + Arrays.equals(priv.getEncoded(), spec1.getEncoded())
                + ":" + Arrays.equals(priv.getEncoded(), spec2.getEncoded())
                + ":" + Arrays.equals(priv.getEncoded(), spec3.getEncoded())
                + ":" + Arrays.equals(priv.getEncoded(), spec4.getEncoded()));
    }

    private static void testKdf(Provider provider) throws Exception {
        KDF k1 = KDF.getInstance("XorKDF");
        KDF k2 = KDF.getInstance("XorKDF", "RemJCE");
        KDF k3 = KDF.getInstance("XorKDF", provider);
        KDF k4 = KDF.getInstance("XorKDF", new ProbeKdfParams(5));
        KDF k5 = KDF.getInstance("XorKDF", new ProbeKdfParams(5), "RemJCE");
        KDF k6 = KDF.getInstance("XorKDF", new ProbeKdfParams(5), provider);
        System.out.println("kdf.info=" + k1.getAlgorithm() + ":" + k2.getProviderName() + ":" + k3.getParameters());
        System.out.println("kdf.params=" + ((ProbeKdfParams) k4.getParameters()).tag()
                + ":" + Arrays.toString(k5.deriveData(new ProbeDeriveSpec(4, (byte) 10)))
                + ":" + k6.deriveKey("AES", new ProbeDeriveSpec(4, (byte) 10)).getAlgorithm());
        try {
            KDF.getInstance("XorKDF", new ProbeKdfParams(-1), provider);
        } catch (InvalidAlgorithmParameterException ok) {
            System.out.println("kdf.badparams");
        }
    }

    private static void testKem(Provider provider) throws Exception {
        KEM kem1 = KEM.getInstance("XorKEM");
        KEM kem2 = KEM.getInstance("XorKEM", provider);
        KEM kem3 = KEM.getInstance("XorKEM", "RemJCE");
        System.out.println("kem.alg=" + kem1.getAlgorithm() + ":" + kem2.getAlgorithm() + ":" + kem3.getAlgorithm());

        KeyPairGenerator kpg = KeyPairGenerator.getInstance("RSA");
        kpg.initialize(2048);
        KeyPair kp = kpg.generateKeyPair();

        KEM.Encapsulator enc = kem1.newEncapsulator(kp.getPublic());
        KEM.Decapsulator dec = kem1.newDecapsulator(kp.getPrivate());
        System.out.println("kem.meta=" + enc.providerName() + ":" + enc.secretSize() + ":" + enc.encapsulationSize()
                + ":" + dec.providerName() + ":" + dec.secretSize() + ":" + dec.encapsulationSize());

        KEM.Encapsulated eFull = enc.encapsulate();
        SecretKey dFull = dec.decapsulate(eFull.encapsulation());
        System.out.println("kem.full=" + eFull.key().getAlgorithm() + ":"
                + Arrays.equals(eFull.key().getEncoded(), dFull.getEncoded()));

        KEM.Encapsulated eSlice = enc.encapsulate(2, 6, "AES");
        SecretKey dSlice = dec.decapsulate(eSlice.encapsulation(), 2, 6, "AES");
        System.out.println("kem.slice=" + eSlice.key().getAlgorithm() + ":"
                + Arrays.toString(eSlice.key().getEncoded()) + ":"
                + Arrays.equals(eSlice.key().getEncoded(), dSlice.getEncoded()));

        try {
            enc.encapsulate(0, 99, "AES");
        } catch (IndexOutOfBoundsException ok) {
            System.out.println("kem.oob");
        }
        try {
            dec.decapsulate(new byte[]{1});
        } catch (DecapsulateException ok) {
            System.out.println("kem.decap.err");
        }
    }
}
