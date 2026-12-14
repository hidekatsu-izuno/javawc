import java.math.BigInteger;
import java.security.Key;
import javax.crypto.interfaces.DHKey;
import javax.crypto.interfaces.DHPrivateKey;
import javax.crypto.interfaces.DHPublicKey;
import javax.crypto.interfaces.PBEKey;
import javax.crypto.spec.DHParameterSpec;

public class CryptoInterfacesProbe {
    static abstract class TestKey implements Key {
        public String getFormat() { return null; }
        public byte[] getEncoded() { return null; }
    }
    static abstract class Params extends TestKey implements DHKey {
        public String getAlgorithm() { return "DH"; }
        public DHParameterSpec getParams() {
            return new DHParameterSpec(BigInteger.valueOf(23), BigInteger.valueOf(5), 4);
        }
    }
    static final class Public extends Params implements DHPublicKey {
        public BigInteger getY() { return BigInteger.valueOf(8); }
    }
    static final class Private extends Params implements DHPrivateKey {
        public BigInteger getX() { return BigInteger.valueOf(6); }
    }
    static final class Password extends TestKey implements PBEKey {
        public String getAlgorithm() { return "PBE"; }
        public char[] getPassword() { return new char[] {'a', 'b'}; }
        public byte[] getSalt() { return new byte[] {42}; }
        public int getIterationCount() { return 12; }
    }
    static void inspect(Class<?> type, Key key) throws Exception {
        System.out.println(type.isInterface());
        System.out.println(type.isInstance(key));
        System.out.println(type.getDeclaredField("serialVersionUID").get(null));
        System.out.println(key.getAlgorithm());
        if (key instanceof DHKey) {
            DHParameterSpec params = ((DHKey) key).getParams();
            System.out.println(params.getP());
            System.out.println(params.getG());
            System.out.println(params.getL());
        }
    }
    public static void main(String[] args) throws Exception {
        DHPublicKey pub = new Public();
        DHPrivateKey priv = new Private();
        PBEKey password = new Password();
        inspect(DHPublicKey.class, pub);
        inspect(DHPrivateKey.class, priv);
        inspect(PBEKey.class, password);
        System.out.println(DHKey.class.getMethod("getParams").getReturnType().getName());
        System.out.println(pub.getY());
        System.out.println(priv.getX());
        System.out.println(password.getIterationCount());
        System.out.println(password.getPassword()[1]);
        System.out.println(password.getSalt()[0]);
    }
}
