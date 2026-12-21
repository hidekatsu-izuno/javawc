import java.security.*;
import java.security.spec.*;
import java.util.Arrays;

public class JcaDigestSignatureProbe {
    public static final class Example extends MessageDigestSpi {
        private byte count;
        protected void engineUpdate(byte b) { count++; }
        protected void engineUpdate(byte[] b, int start, int length) { count += length; }
        protected byte[] engineDigest() {
            byte[] result = {count};
            engineReset();
            return result;
        }
        protected void engineReset() { count = 0; }
    }

    public static void main(String[] args) throws Exception {
        Provider sun = Security.getProvider("SUN");
        MessageDigest first = MessageDigest.getInstance("SHA-256", sun);
        System.out.println(first.getProvider() == sun);
        System.out.print(first);
        first.update((byte) 0x41);
        MessageDigest copy = (MessageDigest) first.clone();
        System.out.print(copy);
        copy.update((byte) 0x42);
        System.out.println(Arrays.toString(first.digest()));
        System.out.println(Arrays.toString(copy.digest()));
        System.out.print(first);
        System.out.println(MessageDigest.getInstance("SHA-512", "SUN").getProvider().getName());
        try {
            MessageDigest.getInstance("SHA-256", "absent");
            throw new AssertionError();
        } catch (NoSuchProviderException expected) {
            System.out.println("missing");
        }
        Provider custom = new Provider("Guest", "1", "Example") {
            { putService(new Service(this, "MessageDigest", "Example", Example.class.getName(), null, null)); }
        };
        MessageDigest digest = MessageDigest.getInstance("Example", custom);
        digest.update((byte) 3);
        System.out.println(digest.getProvider().getName() + ":" + digest.digest(new byte[3])[0]);
        Signature rsa = Signature.getInstance("SHA256withRSA");
        System.out.println(rsa);
        System.out.println(rsa.getProvider().getName());
        System.out.println(Signature.getInstance("SHA256withRSA", rsa.getProvider()).getAlgorithm());
        System.out.println(Signature.getInstance("SHA256withECDSA").getProvider().getName());
        Signature pss = Signature.getInstance("RSASSA-PSS");
        pss.setParameter(new PSSParameterSpec("SHA-256", "MGF1", MGF1ParameterSpec.SHA256, 32, 1));
        System.out.println(pss.getParameters().getParameterSpec(PSSParameterSpec.class).getSaltLength());
    }
}
