import java.math.BigInteger;
import java.security.spec.*;
import java.security.InvalidParameterException;

public class SecuritySpecsProbe {
    public static void main(String[] args) {
        BigInteger a = BigInteger.ONE, b = BigInteger.TWO, n = BigInteger.TEN;
        int[] terms = {7, 6, 3};
        ECFieldF2m binary = new ECFieldF2m(163, terms);
        terms[0] = 11;
        ECFieldF2m copy = new ECFieldF2m(163, binary.getReductionPolynomial());
        System.out.println(copy.equals(binary) + ":" + copy.hashCode() + ":" + copy.getMidTermsOfReductionPolynomial()[0]);
        try { new ECFieldF2m(163, new int[] {3, 6, 7}); }
        catch (IllegalArgumentException expected) { System.out.println("order"); }
        System.out.println(RSAKeyGenParameterSpec.F0 + ":" + RSAKeyGenParameterSpec.F4);
        RSAKeyGenParameterSpec rsa = new RSAKeyGenParameterSpec(2048, a, PSSParameterSpec.DEFAULT);
        System.out.println(rsa.getKeysize() + ":" + rsa.getKeyParams());
        RSAOtherPrimeInfo[] extra = {new RSAOtherPrimeInfo(a, b, n)};
        RSAMultiPrimePrivateCrtKeySpec key = new RSAMultiPrimePrivateCrtKeySpec(n, b, a, a, b, n, a, b, extra);
        extra[0] = null;
        System.out.println(key.getModulus() + ":" + key.getPrivateExponent() + ":" + key.getPublicExponent()
                + ":" + key.getOtherPrimeInfo()[0].getPrime());
        System.out.println(new DSAGenParameterSpec(2048, 224).getSeedLength());
        try {
            new DSAGenParameterSpec(2048, 160);
        } catch (IllegalArgumentException expected) { System.out.println("invalid"); }
        byte[] data = {1, 2};
        X509EncodedKeySpec encoded = new X509EncodedKeySpec(data, "RSA");
        EdDSAParameterSpec context = new EdDSAParameterSpec(false, data);
        EdECPrivateKeySpec ed = new EdECPrivateKeySpec(NamedParameterSpec.ED25519, data);
        XECPrivateKeySpec xe = new XECPrivateKeySpec(NamedParameterSpec.X25519, data);
        data[0] = 4;
        encoded.getEncoded()[0] = 5;
        ed.getBytes()[0] = 5;
        xe.getScalar()[0] = 5;
        context.getContext().get()[0] = 5;
        System.out.println(encoded.getAlgorithm() + ":" + encoded.getEncoded()[0] + ":" + context.getContext().get()[0]);
        System.out.println(ed.getParams().getName() + ":" + ed.getBytes()[0] + ":" + xe.getScalar()[0]);
        System.out.println(new EdDSAParameterSpec(true).getContext().isPresent());
        try {
            new EdDSAParameterSpec(false, new byte[256]);
        } catch (InvalidParameterException expected) { System.out.println("too long"); }
        System.out.println(NamedParameterSpec.ML_DSA_44.getName() + ":" + NamedParameterSpec.ML_KEM_1024.getName());
    }
}
