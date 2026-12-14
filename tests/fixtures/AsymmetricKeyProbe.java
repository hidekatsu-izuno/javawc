import java.math.BigInteger;
import java.security.AsymmetricKey;
import java.security.DEREncodable;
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
    static void check(AsymmetricKey key) {
        System.out.println(DEREncodable.class.isInstance(key));
        System.out.println(key.getParams() == null);
        System.out.println(key.getParams() == ((DHKey) key).getParams());
    }
    public static void main(String[] args) {
        check(new Public());
        check(new WithParams());
    }
}
