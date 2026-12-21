import java.security.*;
import java.util.Arrays;

public class SecureRandomParametersProbe {
    public static class TestProvider extends Provider {
        public TestProvider() {
            super("ArchiveRandom", "1.0", "fixture");
            putService(new Service(this, "SecureRandom", "Fixture",
                    Engine.class.getName(), null, null));
        }
    }

    public static class Engine extends SecureRandomSpi {
        private final SecureRandomParameters initial;

        public Engine(SecureRandomParameters initial) {
            super(initial);
            this.initial = initial;
        }

        protected void engineSetSeed(byte[] bytes) {}
        protected byte[] engineGenerateSeed(int count) { return new byte[count]; }
        protected void engineNextBytes(byte[] bytes) { throw new AssertionError(); }
        protected void engineNextBytes(byte[] bytes, SecureRandomParameters params) {
            Arrays.fill(bytes, ((DrbgParameters.NextBytes) params).getAdditionalInput()[0]);
        }
        protected SecureRandomParameters engineGetParameters() { return initial; }
        protected void engineReseed(SecureRandomParameters params) {
            System.out.println(params == null ? "default" : "explicit");
        }
    }

    public static void main(String[] args) throws Exception {
        var strength = DrbgParameters.instantiation(128, DrbgParameters.Capability.NONE, null);
        var provider = new TestProvider();
        var random = SecureRandom.getInstance("Fixture", strength, provider);
        System.out.println(random.toString() + ":" + (random.getParameters() == strength));
        random.reseed();
        random.reseed(DrbgParameters.reseed(false, null));
        byte[] output = new byte[3];
        random.nextBytes(output, DrbgParameters.nextBytes(128, false, new byte[]{17}));
        System.out.println(Arrays.toString(output));
        SecureRandom strong = SecureRandom.getInstanceStrong();
        strong.nextBytes(output);
        System.out.println(strong.getProvider() != null);
        var sha1 = SecureRandom.getInstance("SHA1PRNG");
        System.out.println(sha1.toString() + ":" + (sha1.getParameters() == null));
        try {
            sha1.reseed();
            throw new AssertionError();
        } catch (UnsupportedOperationException expected) {
            System.out.println("unsupported");
        }
        try {
            SecureRandom.getInstance("Fixture", (SecureRandomParameters) null);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println("null");
        }
        try {
            SecureRandom.getInstance("Fixture", strength, "unknown-provider");
            throw new AssertionError();
        } catch (NoSuchProviderException expected) {
            System.out.println("unknown-provider");
        }
    }
}
