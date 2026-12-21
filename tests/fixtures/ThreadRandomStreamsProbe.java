import java.util.concurrent.ThreadLocalRandom;

public final class ThreadRandomStreamsProbe {
    private static void reject(Runnable sample) {
        try {
            sample.run();
            throw new AssertionError("invalid argument accepted");
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
    }

    public static void main(String[] args) {
        ThreadLocalRandom r = ThreadLocalRandom.current();
        for (int i = 0; i < 128; i++) {
            r.nextBoolean();
            float f = r.nextFloat(0.25f);
            float g = r.nextFloat(-7.5f, -4.5f);
            double d = r.nextDouble(0.75);
            double e = r.nextDouble(-10.0, 5.0);
            if (!(f >= 0 && f < 0.25f && g >= -7.5f && g < -4.5f
                    && d >= 0 && d < 0.75 && e >= -10.0 && e < 5.0))
                throw new AssertionError("out of range");
        }
        System.out.println(r.ints().limit(4).toArray().length + ":" + r.ints(5).toArray().length);
        System.out.println(r.ints(-10, -9).limit(6).sum() + ":" + r.ints(4, 3, 4).sum());
        System.out.println(r.longs().limit(4).toArray().length + ":" + r.longs(5).toArray().length);
        System.out.println(r.longs(7, 8).limit(6).sum() + ":" + r.longs(4, -3, -2).sum());
        System.out.println(r.doubles().limit(4).toArray().length + ":" + r.doubles(5).toArray().length);
        System.out.println(r.doubles(-3, -2).limit(6).allMatch(x -> x >= -3 && x < -2)
                + ":" + r.doubles(4, 7, 8).allMatch(x -> x >= 7 && x < 8));
        System.out.println(r.ints(0).count() + ":" + r.longs(0).count() + ":" + r.doubles(0).count());
        reject(() -> r.nextDouble(Double.POSITIVE_INFINITY));
        reject(() -> r.nextDouble(1.0, 1.0));
        reject(() -> r.nextFloat(Float.NaN));
        reject(() -> r.nextFloat(3.0f, 2.0f));
        reject(() -> r.ints(-1));
        reject(() -> r.longs(1, 3, 3));
        reject(() -> r.doubles(0, 5, 4));
    }
}
