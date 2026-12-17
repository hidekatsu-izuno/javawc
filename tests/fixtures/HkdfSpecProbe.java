import java.util.Arrays;
import javax.crypto.spec.*;

public class HkdfSpecProbe {
    public static void main(String[] args) {
        byte[] info = {3, 5, 7};
        SecretKeySpec key = new SecretKeySpec(info, "Generic");
        HKDFParameterSpec.Builder builder = HKDFParameterSpec.ofExtract()
            .addIKM(info).addIKM(new byte[0]).addSalt(key);
        HKDFParameterSpec.Extract first = builder.extractOnly();
        HKDFParameterSpec.ExtractThenExpand next = builder.addIKM(key).addSalt(info).thenExpand(info, 16);
        HKDFParameterSpec.Expand last = HKDFParameterSpec.expandOnly(key, null, 33);
        info[1] = 42;
        next.info()[2] = 99;
        System.out.println(first.ikms().size() + ":" + first.salts().size() + ":" + (first.salts().get(0)==key));
        System.out.println(first.ikms().get(0).getAlgorithm() + ":" + Arrays.toString(first.ikms().get(0).getEncoded()));
        System.out.println(next.ikms().size() + ":" + next.salts().size() + ":" + next.length() + ":" + Arrays.toString(next.info()));
        System.out.println((last.prk() == key) + ":" + last.length() + ":" + (last.info()==null));
        try { first.ikms().add(key); } catch (UnsupportedOperationException e) { System.out.println("immutable"); }
        try { builder.thenExpand(null,0); } catch (IllegalArgumentException e) { System.out.println(e); }
        try { builder.addIKM((byte[])null); } catch (NullPointerException e) { System.out.println(e); }
        ChaCha20ParameterSpec spec = new ChaCha20ParameterSpec(new byte[12], -1);
        spec.getNonce()[0] = 4;
        System.out.println(spec.getNonce()[0] + ":" + spec.getCounter());
        try { new ChaCha20ParameterSpec(new byte[11], 3); } catch (IllegalArgumentException e) { System.out.println(e); }
    }
}
