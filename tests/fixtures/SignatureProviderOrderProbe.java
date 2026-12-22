import java.security.*;

public class SignatureProviderOrderProbe {
    private static final String ALGORITHM = "SHA256withRSA";
    private static final String NAME = "SunRsaSign";

    private static final class Empty extends Provider {
        Empty() { super(NAME, 1.0, "No registered services"); }
    }

    private static void check(boolean ok) {
        if (!ok) throw new AssertionError();
    }

    public static void main(String[] args) throws Exception {
        Provider original = Security.getProvider(NAME);
        Signature existing = Signature.getInstance(ALGORITHM, NAME);
        Security.removeProvider(NAME);
        try {
            check(existing.getProvider() == original);
            check(Signature.getInstance(ALGORITHM, original).getProvider() == original);
            check(KeyFactory.getInstance("RSA", original).getProvider() == original);
            check(KeyPairGenerator.getInstance("RSA", original).getProvider() == original);
            try {
                Signature.getInstance(ALGORITHM, NAME);
                throw new AssertionError();
            } catch (NoSuchProviderException expected) { System.out.println("removed"); }
            check(Security.addProvider(new Empty()) > 0);
            try {
                Signature.getInstance(ALGORITHM, NAME);
                throw new AssertionError();
            } catch (NoSuchAlgorithmException expected) { System.out.println("empty"); }
            try {
                KeyFactory.getInstance("RSA", NAME);
                throw new AssertionError();
            } catch (NoSuchAlgorithmException expected) { System.out.println("no keys"); }
            check(existing.getProvider() == original);
        } finally {
            Security.removeProvider(NAME);
            Security.addProvider(original);
        }
        check(Signature.getInstance(ALGORITHM).getProvider() == original);
        System.out.println("restored");
    }
}
