import java.io.Serializable;
import java.lang.reflect.Modifier;
import java.util.concurrent.atomic.DoubleAdder;
import java.util.concurrent.atomic.LongAdder;

public final class AdderProbe {
    private static final class Adjusted extends LongAdder {
        @Override public void add(long value) {
            super.add(value * 2);
        }

        @Override public long sum() {
            return super.sum() + 3;
        }
    }

    public static void main(String[] args) throws InterruptedException {
        LongAdder longs = new LongAdder();
        System.out.println(longs.sum());
        longs.add(Long.MAX_VALUE);
        longs.increment();
        System.out.println(longs.longValue() + " " + longs.intValue() + " " + longs.doubleValue());
        longs.decrement();
        System.out.println(longs.sumThenReset() + " " + longs.sum());
        Thread left = new Thread(() -> {
            for (int i = 0; i < 1000; i++) longs.increment();
        });
        Thread right = new Thread(() -> {
            for (int i = 0; i < 1000; i++) longs.add(2);
        });
        left.start();
        right.start();
        left.join();
        right.join();
        System.out.println(longs + " " + (longs instanceof Serializable));
        longs.reset();
        System.out.println(longs.intValue());

        LongAdder adjusted = new Adjusted();
        adjusted.increment();
        System.out.println(adjusted + " " + adjusted.intValue() + " " + adjusted.sumThenReset());
        System.out.println(LongAdder.class.getSuperclass().getSimpleName() + " "
                + Modifier.isAbstract(LongAdder.class.getSuperclass().getModifiers()));

        DoubleAdder doubles = new DoubleAdder();
        doubles.add(1.25);
        doubles.add(-0.5);
        System.out.println(doubles + " " + doubles.intValue() + " " + doubles.longValue() + " " + doubles.floatValue());
        System.out.println(doubles.sumThenReset() + " " + Double.doubleToLongBits(doubles.sum()));
        doubles.add(Double.POSITIVE_INFINITY);
        System.out.println(doubles.intValue() + " " + doubles.longValue());
        doubles.add(Double.NEGATIVE_INFINITY);
        System.out.println(doubles + " " + doubles.intValue());
        doubles.reset();
        System.out.println(doubles.doubleValue());
    }
}
