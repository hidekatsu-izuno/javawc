import java.io.IOException;
import java.math.BigInteger;
import java.security.*;
import java.security.spec.*;
import java.util.Arrays;
import javax.crypto.KeyAgreement;
import javax.crypto.spec.*;

public class DhParametersProbe {
    private static void roundTrip(AlgorithmParameters source) throws Exception {
        DHParameterSpec values = source.getParameterSpec(DHParameterSpec.class);
        byte[] encoded = source.getEncoded();
        AlgorithmParameters parsed = AlgorithmParameters.getInstance("DiffieHellman", source.getProvider());
        try {
            parsed.init(Arrays.copyOf(encoded, encoded.length + 1));
            throw new AssertionError();
        } catch (IOException expected) {
            System.out.println("trailing bytes");
        }
        parsed.init(encoded, "ASN.1");
        encoded[0] = 0;
        DHParameterSpec copy = (DHParameterSpec) parsed.getParameterSpec(AlgorithmParameterSpec.class);
        System.out.println(copy.getP().equals(values.getP()) + ":" + copy.getG().equals(values.getG())
                + ":" + copy.getL() + ":" + Arrays.equals(source.getEncoded(), parsed.getEncoded("ASN.1")));
        try {
            parsed.getParameterSpec(IvParameterSpec.class);
            throw new AssertionError();
        } catch (InvalidParameterSpecException expected) {
            System.out.println("wrong spec");
        }
    }

    public static void main(String[] args) throws Exception {
        for (int length : new int[]{0, 4}) {
            AlgorithmParameters params = AlgorithmParameters.getInstance("DH", "SunJCE");
            params.init(new DHParameterSpec(BigInteger.valueOf(23), BigInteger.TWO, length));
            System.out.println(params);
            System.out.println(Arrays.toString(params.getEncoded()));
            roundTrip(params);
        }
        AlgorithmParameterGenerator generator = AlgorithmParameterGenerator.getInstance("DiffieHellman");
        System.out.println(generator.getAlgorithm() + ":" + generator.getProvider().getName());
        try {
            generator.init(1030);
            throw new AssertionError();
        } catch (InvalidParameterException expected) {
            System.out.println("invalid size");
        }
        try {
            generator.init(new DHGenParameterSpec(1024, 1025));
            throw new AssertionError();
        } catch (InvalidAlgorithmParameterException expected) {
            System.out.println("invalid length");
        }
        generator.init(1024);
        generator.init(new DHGenParameterSpec(1024, 224), new SecureRandom());
        AlgorithmParameters generated = generator.generateParameters();
        DHParameterSpec spec = generated.getParameterSpec(DHParameterSpec.class);
        System.out.println(generated.getAlgorithm() + ":" + spec.getP().bitLength() + ":" + spec.getL());
        roundTrip(generated);
        KeyPairGenerator keys = KeyPairGenerator.getInstance("DH");
        keys.initialize(spec);
        KeyPair a = keys.generateKeyPair(), b = keys.generateKeyPair();
        KeyAgreement left = KeyAgreement.getInstance("DH"), right = KeyAgreement.getInstance("DH");
        left.init(a.getPrivate());
        right.init(b.getPrivate());
        left.doPhase(b.getPublic(), true);
        right.doPhase(a.getPublic(), true);
        System.out.println(Arrays.equals(left.generateSecret(), right.generateSecret()));
    }
}
