import java.io.IOException;
import java.math.BigInteger;
import java.security.*;
import java.security.spec.*;
import java.security.interfaces.DSAPublicKey;
import java.util.Arrays;
import javax.crypto.spec.DHGenParameterSpec;

public class DsaParametersProbe {
    static DSAParameterSpec roundTrip(AlgorithmParameters params) throws Exception {
        byte[] der = params.getEncoded();
        AlgorithmParameters loaded = AlgorithmParameters.getInstance("1.2.840.10040.4.1", params.getProvider());
        try {
            loaded.init(Arrays.copyOf(der, der.length + 1));
            throw new AssertionError();
        } catch (IOException expected) {
            System.out.println("trailing bytes");
        }
        loaded.init(der, "ASN.1");
        der[0] = 0;
        DSAParameterSpec src = params.getParameterSpec(DSAParameterSpec.class);
        DSAParameterSpec dst = (DSAParameterSpec) loaded.getParameterSpec(AlgorithmParameterSpec.class);
        System.out.println(src.getP().bitLength() + "/" + src.getQ().bitLength() + ":"
            + src.getP().equals(dst.getP()) + ":" + src.getQ().equals(dst.getQ()) + ":"
            + src.getG().equals(dst.getG()) + ":" + Arrays.equals(params.getEncoded(), loaded.getEncoded("ASN.1")));
        return dst;
    }

    static void sign(DSAParameterSpec spec) throws Exception {
        KeyPairGenerator keys = KeyPairGenerator.getInstance("DSA", "SUN");
        keys.initialize(spec);
        KeyPair first = keys.generateKeyPair();
        KeyPair second = keys.generateKeyPair();
        DSAPublicKey pub = (DSAPublicKey) first.getPublic();
        System.out.println(pub.getParams().getP().equals(spec.getP()) + ":"
            + pub.getParams().getQ().equals(spec.getQ()) + ":" + pub.getParams().getG().equals(spec.getG()));
        Signature signer = Signature.getInstance("SHA256withDSA");
        signer.initSign(first.getPrivate());
        signer.update((byte) 42);
        byte[] signature = signer.sign();
        signer.initVerify(first.getPublic());
        signer.update((byte) 42);
        System.out.println(signer.verify(signature));
        signer.initVerify(second.getPublic());
        signer.update((byte) 42);
        System.out.println(signer.verify(signature));
        keys.initialize(1024);
        DSAPublicKey reset = (DSAPublicKey) keys.generateKeyPair().getPublic();
        System.out.println(reset.getParams().getP().bitLength());
    }

    public static void main(String[] args) throws Exception {
        AlgorithmParameters params = AlgorithmParameters.getInstance("DSA", "SUN");
        params.init(new DSAParameterSpec(BigInteger.valueOf(23), BigInteger.valueOf(11), BigInteger.TWO));
        System.out.println(params);
        System.out.println(Arrays.toString(params.getEncoded()));
        roundTrip(params);
        AlgorithmParameterGenerator generator = AlgorithmParameterGenerator.getInstance("DSA");
        System.out.println(generator.getProvider().getName());
        try {
            generator.init(1030);
            throw new AssertionError();
        } catch (InvalidParameterException expected) {
            System.out.println("invalid size");
        }
        try {
            generator.init(new DHGenParameterSpec(1024, 160));
            throw new AssertionError();
        } catch (InvalidAlgorithmParameterException expected) {
            System.out.println("wrong spec");
        }
        generator.init(1024);
        roundTrip(generator.generateParameters());
        generator.init(new DSAGenParameterSpec(2048, 256), new SecureRandom());
        roundTrip(generator.generateParameters());
        generator.init(2048);
        sign(roundTrip(generator.generateParameters()));
    }
}
