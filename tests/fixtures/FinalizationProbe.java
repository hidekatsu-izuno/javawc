public final class FinalizationProbe {
    private static volatile Candidate live;
    private static volatile Resurrected survivor;
    private static volatile int inherited;
    private static volatile int throwing;
    private static volatile int premature;
    private static volatile int partial;
    private static volatile int reserved;
    private static volatile int resurrection;

    private static class Candidate {
        Candidate() {}
        Candidate(int ignored) {}

        @Override
        protected void finalize() {
            inherited++;
        }
    }

    private static final class Inherited extends Candidate {}

    private static final class Throwing {
        @Override
        protected void finalize() {
            throwing++;
            throw new IllegalStateException("discarded");
        }
    }

    private static final class BeforeSuper extends Candidate {
        BeforeSuper() {
            super(fail());
        }

        @Override
        protected void finalize() {
            premature++;
        }
    }

    private static final class AfterSuper extends Candidate {
        AfterSuper() {
            fail();
        }

        @Override
        protected void finalize() {
            partial++;
        }
    }

    private static final class Kept extends Candidate {
        @Override
        protected void finalize() {
            reserved++;
        }
    }

    private static final class Resurrected {
        @Override
        protected void finalize() {
            resurrection++;
            survivor = this;
        }
    }

    private static int fail() {
        throw new IllegalStateException("constructor");
    }

    private static void allocate() {
        new Inherited();
        new Throwing();
        new Resurrected();
        try {
            new BeforeSuper();
        } catch (IllegalStateException expected) {
        }
        try {
            new AfterSuper();
        } catch (IllegalStateException expected) {
        }
    }

    private static void discard() {
        survivor = null;
        live = null;
    }

    public static void main(String[] args) {
        Runtime vm = Runtime.getRuntime();
        live = new Kept();
        allocate();
        for (int i = 0; i < 8; i++) {
            vm.gc();
            vm.runFinalization();
        }
        System.out.println(inherited + ":" + throwing + ":" + premature + ":" + partial);
        System.out.println(reserved + ":" + (live != null));
        System.out.println(resurrection + ":" + (survivor != null));
        discard();
        for (int i = 0; i < 8; i++) {
            System.gc();
            System.runFinalization();
        }
        System.out.println(reserved + ":" + resurrection + ":" + (survivor == null));
    }
}
