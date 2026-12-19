import java.security.*;
import java.security.spec.AlgorithmParameterSpec;
import javax.crypto.*;
import javax.crypto.spec.*;

// Synthetic services report their arguments. No real keys or algorithms are used.
public class JceServicesProbe {
    public static final class Services extends Provider {
        public Services() {
            super("ProbeJCE", "1", "dispatch tests");
            putService(new Service(this, "KeyAgreement", "Probe", Agreement.class.getName(), null, null));
            putService(new Service(this, "ExemptionMechanism", "Probe", Exemption.class.getName(), null, null));
        }
    }

    public static final class Agreement extends KeyAgreementSpi {
        protected void engineInit(Key key, SecureRandom random) {
            System.out.println("init " + (random != null));
        }
        protected void engineInit(Key key, AlgorithmParameterSpec params, SecureRandom random) {
            System.out.println("spec " + (params != null) + " " + (random != null));
        }
        protected Key engineDoPhase(Key key, boolean last) { return last ? null : key; }
        protected byte[] engineGenerateSecret() { return new byte[]{12}; }
        protected int engineGenerateSecret(byte[] out, int n) { out[n] = 7; return 1; }
        protected SecretKey engineGenerateSecret(String algorithm) {
            return new SecretKeySpec(new byte[]{3}, algorithm);
        }
    }

    public static final class Exemption extends ExemptionMechanismSpi {
        private byte call;
        protected int engineGetOutputSize(int input) { return input + 1; }
        protected void engineInit(Key key) throws InvalidKeyException {
            if (key == null) throw new InvalidKeyException();
            call = 1;
        }
        protected void engineInit(Key key, AlgorithmParameterSpec spec) { call = 2; }
        protected void engineInit(Key key, AlgorithmParameters params) { call = 3; }
        protected byte[] engineGenExemptionBlob() { return new byte[]{call}; }
        protected int engineGenExemptionBlob(byte[] out, int offset) throws ShortBufferException {
            if (out.length <= offset) throw new ShortBufferException();
            out[offset] = call;
            return 1;
        }
    }

    public static void main(String[] args) throws Exception {
        Services provider = new Services();
        SecretKey key = new SecretKeySpec(new byte[]{1}, "Probe");
        byte[] buffer = new byte[2];
        IvParameterSpec spec = new IvParameterSpec(buffer);
        System.out.println(Cipher.getInstance("AES").getExemptionMechanism() == null);
        KeyAgreement agreement = KeyAgreement.getInstance("Probe", provider);
        System.out.println(agreement.getAlgorithm() + ":" + (agreement.getProvider() == provider));
        agreement.init(key);
        agreement.init(key, (SecureRandom)null);
        agreement.init(key, spec);
        agreement.init(key, spec, null);
        System.out.println(agreement.doPhase(key, false) == key);
        System.out.println(agreement.doPhase(key, true) == null);
        System.out.println(agreement.generateSecret()[0]);
        System.out.println(agreement.generateSecret(buffer, 1) + ":" + buffer[1]);
        System.out.println(agreement.generateSecret("Test").getAlgorithm());

        ExemptionMechanism m = ExemptionMechanism.getInstance("Probe", provider);
        System.out.println(m.getName() + ":" + (m.getProvider() == provider));
        try { m.getOutputSize(-1); } catch (IllegalStateException ok) { System.out.println("not initialized"); }
        m.init(key);
        System.out.println(m.getOutputSize(5));
        try { m.getOutputSize(-1); } catch (IllegalArgumentException ok) { System.out.println("negative"); }
        try { m.genExemptionBlob(new byte[0]); } catch (ShortBufferException ok) { System.out.println("short"); }
        System.out.println(m.isCryptoAllowed(key));
        System.out.println(m.genExemptionBlob()[0]);
        System.out.println(m.isCryptoAllowed(new SecretKeySpec(new byte[]{1}, "Probe")));
        System.out.println(m.isCryptoAllowed(new SecretKeySpec(new byte[]{2}, "Probe")));
        System.out.println(m.isCryptoAllowed(null));
        m.init(key, spec);
        System.out.println(m.isCryptoAllowed(key));
        System.out.println(m.genExemptionBlob(buffer) + ":" + buffer[0]);
        m.init(key, (AlgorithmParameters)null);
        System.out.println(m.genExemptionBlob(buffer, 1) + ":" + buffer[1]);
        try { m.init(null); } catch (InvalidKeyException ok) { System.out.println("invalid"); }
        System.out.println(m.isCryptoAllowed(key));
        try { m.genExemptionBlob(); } catch (IllegalStateException ok) { System.out.println("reset"); }

        Security.addProvider(provider);
        try {
            System.out.println(KeyAgreement.getInstance("Probe").getProvider() == provider);
            System.out.println(KeyAgreement.getInstance("Probe", "ProbeJCE").getProvider() == provider);
            System.out.println(ExemptionMechanism.getInstance("Probe").getProvider() == provider);
            System.out.println(ExemptionMechanism.getInstance("Probe", "ProbeJCE").getProvider() == provider);
            try { KeyAgreement.getInstance("Absent"); }
            catch (NoSuchAlgorithmException ok) { System.out.println("absent"); }
            try { ExemptionMechanism.getInstance("Probe", "Absent"); }
            catch (NoSuchProviderException ok) { System.out.println("missing provider"); }
        } finally {
            Security.removeProvider("ProbeJCE");
        }
    }
}
