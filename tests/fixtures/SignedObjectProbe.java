import java.security.*;
import java.util.Arrays;

public class SignedObjectProbe {
    public static void main(String[] args) throws Exception {
        KeyPairGenerator generator = KeyPairGenerator.getInstance("RSA");
        generator.initialize(2048);
        KeyPair pair = generator.generateKeyPair();
        Signature engine = Signature.getInstance("SHA256withRSA");
        byte[] data = {1, 2, 3};
        SignedObject signed = new SignedObject(data, pair.getPrivate(), engine);
        data[0] = 5;
        System.out.println(signed.getAlgorithm());
        System.out.println(Arrays.toString((byte[]) signed.getObject()));
        byte[] signature = signed.getSignature();
        signature[0] ^= 1;
        System.out.println(signature[0] != signed.getSignature()[0]);
        System.out.println(signed.verify(pair.getPublic(), engine));
        System.out.println(signed.verify(generator.generateKeyPair().getPublic(), engine));
        SignedObject copy = (SignedObject) CertificateSerializationProbe.roundTrip(signed);
        System.out.println(copy.verify(pair.getPublic(), engine));
        System.out.println(Arrays.toString((byte[]) copy.getObject()));
    }
}
