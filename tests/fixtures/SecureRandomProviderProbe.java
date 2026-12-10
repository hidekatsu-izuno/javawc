import java.security.Provider;
import java.security.SecureRandom;
import java.security.SecureRandomSpi;
import java.security.Security;
import java.util.Arrays;
import java.util.Collections;

public final class SecureRandomProviderProbe {
    private interface Action {
        SecureRandom get() throws Exception;
    }

    private static void outcome(String label, Action action) {
        try {
            SecureRandom random = action.get();
            System.out.println(label + "=" + random.getAlgorithm() + "|" + random.getProvider().getName());
        } catch (Exception e) {
            System.out.println(label + "=" + e.getClass().getSimpleName() + "|" + e.getMessage());
        }
    }

    public static class Spi extends SecureRandomSpi {
        @Override
        protected void engineSetSeed(byte[] seed) {
            System.out.println("set=" + Arrays.toString(seed));
        }

        @Override
        protected void engineNextBytes(byte[] target) {
            if (target == null) {
                System.out.println("next=null");
            } else {
                Arrays.fill(target, (byte) 9);
            }
        }

        @Override
        protected byte[] engineGenerateSeed(int count) {
            return new byte[] { (byte) count };
        }
    }

    private static final class ArchiveProvider extends Provider {
        ArchiveProvider(boolean threadSafe) {
            super("ArchiveRandom", 1.0, "fixture");
            putService(new Service(this, "SecureRandom", "TestRandom", Spi.class.getName(),
                    Collections.singletonList("Alias"), null));
            putService(new Service(this, "SecureRandom", "BadRandom", Object.class.getName(),
                    null, null));
            putService(new Service(this, "SecureRandom", "TrackingRandom", TrackingSpi.class.getName(),
                    null, Collections.singletonMap("ThreadSafe", Boolean.toString(threadSafe))));
        }
    }

    public static class TrackingSpi extends SecureRandomSpi {
        static SecureRandom active;
        static boolean setLocked;
        static boolean nextLocked;
        static boolean seedLocked;

        @Override
        protected void engineSetSeed(byte[] seed) {
            setLocked = Thread.holdsLock(active);
        }

        @Override
        protected void engineNextBytes(byte[] target) {
            nextLocked = Thread.holdsLock(active);
            throw new AssertionError("callback");
        }

        @Override
        protected byte[] engineGenerateSeed(int count) {
            seedLocked = Thread.holdsLock(active);
            return new byte[count];
        }
    }

    private static final class RawRandom extends SecureRandom {
        RawRandom() {
            super(new Spi(), null);
        }
    }

    public static void main(String[] args) throws Exception {
        Provider sun = Security.getProvider("SUN");
        Provider custom = new ArchiveProvider(false);
        outcome("name", () -> SecureRandom.getInstance("sha1prng", "SUN"));
        outcome("object", () -> SecureRandom.getInstance("NATIVEPRNG", sun));
        outcome("wrong", () -> SecureRandom.getInstance("SNOW", "SUN"));
        outcome("missing", () -> SecureRandom.getInstance("SHA1PRNG", "Missing"));
        outcome("lowercase", () -> SecureRandom.getInstance("SHA1PRNG", "sun"));
        outcome("empty", () -> SecureRandom.getInstance("SHA1PRNG", ""));
        outcome("nullName", () -> SecureRandom.getInstance("SHA1PRNG", (String) null));
        outcome("nullObject", () -> SecureRandom.getInstance("SHA1PRNG", (Provider) null));
        outcome("nullEmpty", () -> SecureRandom.getInstance(null, ""));
        outcome("nullMissing", () -> SecureRandom.getInstance(null, "Missing"));
        outcome("nullSun", () -> SecureRandom.getInstance(null, "SUN"));
        outcome("nullSunObject", () -> SecureRandom.getInstance(null, sun));
        outcome("wrongObject", () -> SecureRandom.getInstance("SNOW", sun));
        outcome("custom", () -> SecureRandom.getInstance("Alias", custom));
        outcome("customUnknown", () -> SecureRandom.getInstance("SNOW", custom));
        outcome("invalidSpi", () -> SecureRandom.getInstance("BadRandom", custom));

        SecureRandom random = SecureRandom.getInstance("TestRandom", custom);
        try {
            random.setSeed((byte[]) null);
        } catch (NullPointerException expected) {
            System.out.println("set=" + expected.getClass().getSimpleName());
        }
        try {
            random.nextBytes(null);
        } catch (NullPointerException expected) {
            System.out.println("next=" + expected.getClass().getSimpleName());
        }
        try {
            System.out.println("negative=" + Arrays.toString(random.generateSeed(-1)));
        } catch (IllegalArgumentException expected) {
            System.out.println("negative=" + expected.getClass().getSimpleName());
        }
        random.setSeed(0x0807060504030201L);
        byte[] bytes = new byte[3];
        random.nextBytes(bytes);
        System.out.println("generated=" + Arrays.toString(bytes) + "|" + Arrays.toString(random.generateSeed(4)));
        System.out.println("identity=" + (random.getProvider() == custom)
                + "|" + (new SecureRandom().getProvider() == sun));
        RawRandom raw = new RawRandom();
        System.out.println("raw=" + raw.getAlgorithm() + "|" + (raw.getProvider() == null)
                + "|" + Arrays.toString(raw.generateSeed(2)));
        System.out.println("throwsName=" + Arrays.toString(SecureRandom.class
                .getMethod("getInstance", String.class, String.class).getExceptionTypes()));
        System.out.println("throwsObject=" + Arrays.toString(SecureRandom.class
                .getMethod("getInstance", String.class, Provider.class).getExceptionTypes()));

        for (boolean safe : new boolean[] { false, true }) {
            TrackingSpi.active = SecureRandom.getInstance("TrackingRandom", new ArchiveProvider(safe));
            TrackingSpi.active.setSeed(new byte[0]);
            boolean byteSeedLocked = TrackingSpi.setLocked;
            TrackingSpi.active.setSeed(1L);
            try {
                TrackingSpi.active.nextBytes(new byte[0]);
            } catch (AssertionError expected) {
                System.out.println("error=" + expected.getMessage());
            }
            TrackingSpi.active.generateSeed(0);
            System.out.println("locks=" + safe + "|" + byteSeedLocked + "|" + TrackingSpi.setLocked
                    + "|" + TrackingSpi.nextLocked + "|" + TrackingSpi.seedLocked
                    + "|" + Thread.holdsLock(TrackingSpi.active));
        }
    }
}
