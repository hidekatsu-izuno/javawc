import java.security.MessageDigest;
import java.security.spec.MGF1ParameterSpec;
import java.util.Arrays;
import javax.crypto.spec.*;

public class CipherSpecsProbe {
    public static void main(String[] args) {
        byte[] data = {1,2,3,4,5,6,7,8,9,-2,11,12};
        RC2ParameterSpec rc2 = new RC2ParameterSpec(83, data, 2);
        RC5ParameterSpec rc5 = new RC5ParameterSpec(1, 16, 32, data, 2);
        PSource.PSpecified source = new PSource.PSpecified(data);
        data[2] = 0;
        rc2.getIV()[1] = 0;
        source.getValue()[1] = 0;
        System.out.println(Arrays.toString(rc2.getIV()));
        System.out.println(Arrays.toString(rc5.getIV()));
        System.out.println(rc2.getEffectiveKeyBits() + ":" + rc5.getVersion() + ":" + rc5.getRounds() + ":" + rc5.getWordSize());
        System.out.println(rc2.equals(new RC2ParameterSpec(83, rc5.getIV())) + ":" + rc2.hashCode());
        System.out.println(rc5.equals(new RC5ParameterSpec(1,16,32,rc2.getIV())) + ":" + rc5.hashCode());
        System.out.println(new RC2ParameterSpec(1).getIV() == null);
        System.out.println(new RC5ParameterSpec(1,16,32).getIV() == null);
        System.out.println(source.getAlgorithm() + Arrays.toString(source.getValue()));
        OAEPParameterSpec def = OAEPParameterSpec.DEFAULT;
        System.out.println(def.getDigestAlgorithm() + ":" + def.getMGFAlgorithm() + ":" +
                (def.getMGFParameters() == MGF1ParameterSpec.SHA1) + ":" + (def.getPSource() == PSource.PSpecified.DEFAULT));
        System.out.println(new OAEPParameterSpec("SHA-256", "MGF1", null, source).getPSource() == source);
        SecretKeySpec a = new SecretKeySpec(data, "TripleDES");
        SecretKeySpec b = new SecretKeySpec(data, "DESede");
        System.out.println(a.equals(b) + ":" + b.equals(a) + ":" + a.hashCode() + ":" + b.hashCode());
        System.out.println(MessageDigest.isEqual(a.getEncoded(), b.getEncoded()));
        System.out.println(MessageDigest.isEqual(data, new byte[12]));
        try { new RC5ParameterSpec(1,2,64,data); }
        catch (IllegalArgumentException e) { System.out.println(e.getClass().getName()); }
    }
}
