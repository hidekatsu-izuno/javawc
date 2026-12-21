import java.nio.ByteBuffer;
import java.security.*;
import java.util.Arrays;

@SuppressWarnings("deprecation")
public class SignatureSpiProbe {
    static final class Probe extends Signature {
        int bytes;
        Object parameter;
        Probe() { super("Probe"); }
        int current() { return state; }
        boolean seen(SecureRandom rng) { return appRandom == rng; }
        protected void engineInitSign(PrivateKey key) { bytes = 0; }
        protected void engineInitVerify(PublicKey key) { bytes = 0; }
        protected void engineUpdate(byte b) { bytes++; }
        protected void engineUpdate(byte[] b, int offset, int length) throws SignatureException {
            if (length > 0 && b[offset] < 0) throw new SignatureException();
            bytes += length;
        }
        protected byte[] engineSign() { return new byte[]{(byte) bytes, 10}; }
        protected boolean engineVerify(byte[] b) { return Arrays.equals(b, engineSign()); }
        protected void engineSetParameter(String name, Object value) { parameter = value; }
        protected Object engineGetParameter(String name) { return parameter; }
    }

    public static void main(String[] args) throws Exception {
        Probe probe = new Probe();
        System.out.println(probe.getAlgorithm() + " " + probe.current() + " " + (probe.getProvider() == null));
        try {
            probe.sign();
            throw new AssertionError();
        } catch (SignatureException expected) { System.out.println("uninitialized"); }
        SecureRandom rng = new SecureRandom();
        probe.initSign(null, rng);
        System.out.println(probe.seen(rng) + " " + probe.current());
        probe.update((byte)1);
        probe.update(new byte[]{2, 3});
        ByteBuffer in = ByteBuffer.wrap(new byte[]{4,5,6}, 1, 2);
        probe.update(in);
        ByteBuffer direct = ByteBuffer.allocateDirect(3);
        direct.put(new byte[]{7,8,9}).flip();
        probe.update(direct);
        System.out.println(in.position() + " " + direct.position());
        byte[] out = new byte[5];
        System.out.println(probe.sign(out, 2, 3) + " " + Arrays.toString(out));
        try {
            probe.sign(out, 0, 1);
            throw new AssertionError();
        } catch (SignatureException expected) { System.out.println(expected.getMessage()); }
        probe.initVerify((PublicKey)null);
        probe.update(new byte[10], 1, 8);
        System.out.println(probe.current() + " " + probe.verify(out, 2, 2) + " " + probe.verify(out));
        probe.setParameter("test", "ok");
        System.out.println(probe.getParameter("test"));
        try {
            probe.getParameters();
            throw new AssertionError();
        } catch (UnsupportedOperationException expected) { System.out.println("no parameters"); }
        try {
            probe.update(ByteBuffer.wrap(new byte[]{-1}));
            throw new AssertionError();
        } catch (ProviderException expected) { System.out.println(expected.getCause().getClass().getName()); }
    }
}
