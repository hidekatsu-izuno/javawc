import java.math.BigInteger;
import java.security.AsymmetricKey;
import java.security.KeyPair;
import java.security.KeyPairGenerator;
import javax.crypto.interfaces.DHKey;
import javax.crypto.interfaces.DHPublicKey;
import javax.crypto.spec.DHParameterSpec;

public class AsymmetricKeyProbe {
    static class Public implements DHPublicKey {
        public String getAlgorithm() { return "DH"; }
        public String getFormat() { return null; }
        public byte[] getEncoded() { return null; }
        public BigInteger getY() { return BigInteger.valueOf(8); }
    }
    static final class WithParams extends Public {
        final DHParameterSpec params = new DHParameterSpec(BigInteger.valueOf(23), BigInteger.valueOf(5));
        public DHParameterSpec getParams() { return params; }
    }
    static void check(AsymmetricKey key) throws Exception {
        System.out.println(Class.forName("java.security.DEREncodable").isInstance(key));
        System.out.println(key.getParams() == null);
        System.out.println(key.getParams() == ((DHKey) key).getParams());
    }
    public static void main(String[] args) throws Exception {
        check(new Public());
        check(new WithParams());
        KeyPairGenerator generator = KeyPairGenerator.getInstance("DH");
        generator.initialize(2048);
        KeyPair pair = generator.generateKeyPair();
        for (AsymmetricKey key : new AsymmetricKey[] {pair.getPublic(), pair.getPrivate()}) {
            DHParameterSpec params = (DHParameterSpec) key.getParams();
            System.out.println(params.getP().bitLength());
            System.out.println(params.getG().equals(((DHKey) key).getParams().getG()));
        }
    }
}
