import java.math.BigInteger;
import java.security.AsymmetricKey;
import java.security.KeyFactory;
import java.security.KeyPair;
import java.security.KeyPairGenerator;
import java.security.interfaces.*;
import java.security.spec.*;
import java.util.Arrays;

public class SecurityInterfacesProbe {
    private static KeyPair generate(String algorithm, int bits) throws Exception {
        KeyPairGenerator generator = KeyPairGenerator.getInstance(algorithm);
        if (bits != 0) generator.initialize(bits);
        System.out.println(algorithm + " " + bits);
        return generator.generateKeyPair();
    }

    private static KeyPair decode(String algorithm, KeyPair pair) throws Exception {
        KeyFactory factory = KeyFactory.getInstance(algorithm);
        return new KeyPair(
                factory.generatePublic(new X509EncodedKeySpec(pair.getPublic().getEncoded())),
                factory.generatePrivate(new PKCS8EncodedKeySpec(pair.getPrivate().getEncoded())));
    }

    private static void rsa(String name) throws Exception {
        KeyPair generated = generate(name, 2048);
        KeyPair decoded = decode(name, generated);
        RSAPublicKey original = (RSAPublicKey) generated.getPublic();
        RSAPrivateCrtKey secret = (RSAPrivateCrtKey) generated.getPrivate();
        RSAPublicKey pub = (RSAPublicKey) decoded.getPublic();
        RSAPrivateCrtKey priv = (RSAPrivateCrtKey) decoded.getPrivate();
        BigInteger modulus = ((RSAKey) priv).getModulus();
        BigInteger exponent = ((RSAPrivateKey) priv).getPrivateExponent();
        BigInteger p = priv.getPrimeP();
        BigInteger q = priv.getPrimeQ();
        System.out.println(modulus.equals(original.getModulus()) && modulus.equals(pub.getModulus())
                && modulus.equals(p.multiply(q)) && exponent.equals(secret.getPrivateExponent()));
        System.out.println(original.getPublicExponent().equals(priv.getPublicExponent())
                && pub.getPublicExponent().equals(secret.getPublicExponent()));
        System.out.println(exponent.mod(p.subtract(BigInteger.ONE)).equals(priv.getPrimeExponentP())
                && exponent.mod(q.subtract(BigInteger.ONE)).equals(priv.getPrimeExponentQ())
                && q.modInverse(p).equals(priv.getCrtCoefficient()));
        System.out.println(((AsymmetricKey) pub).getParams() == null && ((RSAKey) priv).getParams() == null);
    }

    private static void dsa() throws Exception {
        KeyPair generated = generate("DSA", 2048);
        KeyPair decoded = decode("DSA", generated);
        DSAPublicKey pub = (DSAPublicKey) decoded.getPublic();
        DSAPrivateKey priv = (DSAPrivateKey) decoded.getPrivate();
        DSAParams params = ((DSAKey) pub).getParams();
        DSAParams bridge = (DSAParams) ((AsymmetricKey) priv).getParams();
        System.out.println(params.getP().equals(bridge.getP()) && params.getQ().equals(priv.getParams().getQ())
                && params.getG().equals(pub.getParams().getG()));
        System.out.println(pub.getY().equals(params.getG().modPow(priv.getX(), params.getP())));
        System.out.println(priv.getX().equals(((DSAPrivateKey) generated.getPrivate()).getX())
                && pub.getY().equals(((DSAPublicKey) generated.getPublic()).getY()));
    }

    private static boolean onCurve(ECPoint point, EllipticCurve curve) {
        BigInteger x = point.getAffineX();
        BigInteger y = point.getAffineY();
        BigInteger p = ((ECFieldFp) curve.getField()).getP();
        BigInteger rhs = x.multiply(x).add(curve.getA()).multiply(x).add(curve.getB());
        return y.multiply(y).mod(p).equals(rhs.mod(p));
    }

    private static void ec(int bits) throws Exception {
        KeyPair generated = generate("EC", bits);
        KeyPair decoded = decode("EC", generated);
        ECPublicKey pub = (ECPublicKey) decoded.getPublic();
        ECPrivateKey priv = (ECPrivateKey) decoded.getPrivate();
        ECParameterSpec params = ((ECKey) pub).getParams();
        ECParameterSpec bridge = (ECParameterSpec) ((AsymmetricKey) priv).getParams();
        ECPoint original = ((ECPublicKey) generated.getPublic()).getW();
        System.out.println(params.getCurve().getField().getFieldSize() + " " + params.getCofactor());
        System.out.println(onCurve(params.getGenerator(), params.getCurve()) && onCurve(pub.getW(), bridge.getCurve()));
        System.out.println(original.getAffineX().equals(pub.getW().getAffineX())
                && original.getAffineY().equals(pub.getW().getAffineY()));
        System.out.println(params.getOrder().equals(priv.getParams().getOrder())
                && priv.getS().equals(((ECPrivateKey) generated.getPrivate()).getS())
                && priv.getS().signum() > 0 && priv.getS().compareTo(params.getOrder()) < 0);
    }

    private static void ed(String name) throws Exception {
        KeyPair generated = generate(name, 0);
        KeyPair decoded = decode("EdDSA", generated);
        EdECPublicKey pub = (EdECPublicKey) decoded.getPublic();
        EdECPrivateKey priv = (EdECPrivateKey) decoded.getPrivate();
        NamedParameterSpec bridge = (NamedParameterSpec) ((AsymmetricKey) priv).getParams();
        System.out.println(((EdECKey) pub).getParams().getName() + " " + bridge.getName());
        EdECPoint original = ((EdECPublicKey) generated.getPublic()).getPoint();
        System.out.println(original.isXOdd() == pub.getPoint().isXOdd() && original.getY().equals(pub.getPoint().getY()));
        byte[] copy = priv.getBytes().get();
        System.out.println(copy.length + " " + Arrays.equals(copy, ((EdECPrivateKey) generated.getPrivate()).getBytes().get()));
        copy[0] ^= 1;
        System.out.println(!Arrays.equals(copy, priv.getBytes().get()));
    }

    private static void xdh(String name) throws Exception {
        KeyPair generated = generate(name, 0);
        KeyPair decoded = decode("XDH", generated);
        XECPublicKey pub = (XECPublicKey) decoded.getPublic();
        XECPrivateKey priv = (XECPrivateKey) decoded.getPrivate();
        NamedParameterSpec params = (NamedParameterSpec) ((XECKey) pub).getParams();
        NamedParameterSpec bridge = (NamedParameterSpec) ((AsymmetricKey) priv).getParams();
        System.out.println(params.getName() + " " + bridge.getName());
        System.out.println(pub.getU().equals(((XECPublicKey) generated.getPublic()).getU()));
        byte[] copy = priv.getScalar().get();
        System.out.println(copy.length + " " + Arrays.equals(copy, ((XECPrivateKey) generated.getPrivate()).getScalar().get()));
        copy[0] ^= 1;
        System.out.println(!Arrays.equals(copy, priv.getScalar().get()));
    }

    public static void main(String[] args) throws Exception {
        rsa("RSA");
        rsa("RSASSA-PSS");
        dsa();
        ec(256);
        ec(384);
        ec(521);
        ed("Ed25519");
        ed("Ed448");
        xdh("X25519");
        xdh("X448");
    }
}
