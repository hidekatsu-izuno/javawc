import java.math.BigInteger;
import java.security.AsymmetricKey;
import java.security.interfaces.*;
import java.security.spec.*;
import java.util.Optional;

public class SecurityInterfaceDefaultsProbe {
    abstract static class TestKey {
        public String getFormat() { return null; }
        public String getAlgorithm() { return "test"; }
        public byte[] getEncoded() { return null; }
    }

    static class Dsa extends TestKey implements DSAPublicKey {
        public BigInteger getY() { return BigInteger.TWO; }
        public DSAParams getParams() {
            return new DSAParameterSpec(BigInteger.ONE, BigInteger.TWO, BigInteger.TEN);
        }
    }

    static class Ec extends TestKey implements ECPrivateKey {
        public BigInteger getS() { return BigInteger.ONE; }
    }

    static class EcWithParams extends Ec {
        public ECParameterSpec getParams() {
            var field = new ECFieldFp(BigInteger.valueOf(17));
            var curve = new EllipticCurve(field, BigInteger.TWO, BigInteger.ONE);
            return new ECParameterSpec(curve, new ECPoint(BigInteger.ONE, BigInteger.TWO),
                    BigInteger.valueOf(3), 1);
        }
    }

    static class Ed extends TestKey implements EdECPrivateKey {
        public Optional<byte[]> getBytes() { return Optional.empty(); }
        public NamedParameterSpec getParams() { return NamedParameterSpec.ED25519; }
    }

    static class X extends TestKey implements XECPublicKey {
        public BigInteger getU() { return BigInteger.ONE; }
    }

    static class Rsa extends TestKey implements RSAPublicKey {
        public BigInteger getModulus() { return BigInteger.TEN; }
        public BigInteger getPublicExponent() { return BigInteger.TWO; }
    }

    public static void main(String[] args) {
        AsymmetricKey dsa = new Dsa(), ec = new Ec(), ed = new Ed(), x = new X(), rsa = new Rsa();
        System.out.println(((DSAParams) dsa.getParams()).getG());
        System.out.println(((NamedParameterSpec) ed.getParams()).getName());
        AsymmetricKey namedCurve = new EcWithParams();
        System.out.println(((ECParameterSpec) namedCurve.getParams()).getGenerator().getAffineY());
        System.out.println(ec.getParams() == null);
        System.out.println(x.getParams() == null);
        System.out.println(rsa.getParams() == null);
        System.out.println(ECPoint.POINT_INFINITY.getAffineX() == null);
        var p = new ECFieldFp(BigInteger.valueOf(17));
        var equivalent = new ECFieldFp(BigInteger.valueOf(17));
        System.out.println(p.equals(equivalent) && p.hashCode() == equivalent.hashCode());
        byte[] seed = {10, 20};
        var curve = new EllipticCurve(p, BigInteger.TWO, BigInteger.ONE, seed);
        var other = new EllipticCurve(equivalent, BigInteger.TWO, BigInteger.ONE);
        System.out.println(curve.equals(other) && curve.hashCode() == other.hashCode());
        seed[0] = 1;
        curve.getSeed()[1] = 2;
        System.out.println(curve.getSeed()[0] + curve.getSeed()[1]);
    }
}
