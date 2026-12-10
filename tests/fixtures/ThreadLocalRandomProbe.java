import java.util.concurrent.ThreadLocalRandom;

public final class ThreadLocalRandomProbe {
    private static void checkNumbers(ThreadLocalRandom random) {
        boolean sawTrue = false;
        boolean sawFalse = false;
        for (int i = 0; i < 512; i++) {
            sawTrue |= random.nextBoolean();
            sawFalse |= !random.nextBoolean();
            int small = random.nextInt(15);
            int signed = random.nextInt(-21, -3);
            int entire = random.nextInt(Integer.MIN_VALUE, Integer.MAX_VALUE);
            long wide = random.nextLong(-9999999999999L, 427L);
            long overflow = random.nextLong(Long.MIN_VALUE, Long.MAX_VALUE);
            long power = random.nextLong(1L << 43);
            float f = random.nextFloat();
            double d = random.nextDouble();
            if (small < 0 || small >= 15 || signed < -21 || signed >= -3 ||
                    entire == Integer.MAX_VALUE || wide < -9999999999999L || wide >= 427L ||
                    overflow == Long.MAX_VALUE || power < 0 || power >= (1L << 43) ||
                    !(f >= 0 && f < 1) || !(d >= 0 && d < 1)) {
                throw new AssertionError("sample left its range");
            }
        }
        if (!sawTrue || !sawFalse) {
            throw new AssertionError("constant boolean sequence");
        }
    }

    private static void rejected(Runnable operation) {
        try {
            operation.run();
            throw new AssertionError("operation should fail");
        } catch (IllegalArgumentException | UnsupportedOperationException expected) {
            System.out.println(expected.getClass().getSimpleName() + ":" + expected.getMessage());
        }
    }

    public static void main(String[] args) throws InterruptedException {
        ThreadLocalRandom random = ThreadLocalRandom.current();
        System.out.println((random == ThreadLocalRandom.current()) + ":" +
                           random.getClass().getSuperclass().getName());
        System.out.println(random.nextInt(1) + ":" + random.nextLong(1) + ":" +
                           random.nextInt(Integer.MIN_VALUE, Integer.MIN_VALUE + 1) + ":" +
                           random.nextLong(Long.MAX_VALUE - 1, Long.MAX_VALUE));
        checkNumbers(random);
        byte[] bytes = new byte[32];
        random.nextBytes(bytes);
        boolean changed = false;
        for (byte value : bytes) {
            changed |= value != 0;
        }
        System.out.println("filled=" + changed);
        rejected(() -> random.nextInt(0));
        rejected(() -> random.nextLong(-1));
        rejected(() -> random.nextInt(7, 7));
        rejected(() -> random.nextLong(7, 6));
        rejected(() -> random.setSeed(9));
        boolean[] threaded = {false};
        Thread worker = new Thread(() -> {
            ThreadLocalRandom other = ThreadLocalRandom.current();
            checkNumbers(other);
            threaded[0] = random == other;
        });
        worker.start();
        worker.join();
        System.out.println("worker=" + threaded[0]);
    }
}
