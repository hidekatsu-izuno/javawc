import java.io.Serializable;
import java.util.concurrent.atomic.DoubleAccumulator;
import java.util.concurrent.atomic.LongAccumulator;
import java.util.function.LongBinaryOperator;

public class AccumulatorProbe {
    static final class Product implements LongBinaryOperator {
        @Override
        public long applyAsLong(long old, long n) {
            if (n < 0) throw new IllegalArgumentException("negative");
            return old * n;
        }
    }

    static final class Adjusted extends LongAccumulator {
        Adjusted() { super(new Product(), 1); }
        @Override
        public long get() { return super.get() + 10; }
    }

    static void show(Number n) {
        System.out.println(n.toString() + " " + n.intValue() + " " + n.longValue()
                + " " + n.floatValue() + " " + n.doubleValue());
    }

    public static void main(String[] args) throws InterruptedException {
        LongAccumulator product = new LongAccumulator(new Product(), 1);
        System.out.println(product instanceof Serializable);
        System.out.println(product.get());
        product.accumulate(3);
        product.accumulate(5);
        product.accumulate(1);
        try {
            product.accumulate(-2);
        } catch (IllegalArgumentException e) {
            System.out.println(e.getMessage());
        }
        show(product);
        System.out.println(product.getThenReset() + "/" + product.get());
        product.accumulate(Long.MAX_VALUE);
        product.accumulate(2);
        System.out.println(product.get());
        product.reset();
        System.out.println(product.get());

        LongAccumulator total = new LongAccumulator((old, n) -> old + n, 0);
        Thread left = new Thread(() -> {
            for (int i = 0; i < 100; i++) total.accumulate(i);
        });
        Thread right = new Thread(() -> {
            for (int i = 0; i < 100; i++) total.accumulate(i + 1);
        });
        left.start();
        right.start();
        left.join();
        right.join();
        System.out.println(total.get());

        LongAccumulator adjusted = new Adjusted();
        adjusted.accumulate(5);
        show(adjusted);
        System.out.println(adjusted.getThenReset() + "/" + adjusted.get());
        LongAccumulator missing = new LongAccumulator(null, 7);
        try {
            missing.accumulate(1);
        } catch (NullPointerException e) {
            System.out.println("null operator " + missing.get());
        }

        DoubleAccumulator sum = new DoubleAccumulator((old, n) -> old + n, -0.0);
        System.out.println(sum instanceof Serializable);
        System.out.println(Double.doubleToRawLongBits(sum.get()));
        sum.accumulate(0.0);
        System.out.println(Double.doubleToRawLongBits(sum.get()));
        sum.accumulate(-3.5);
        sum.accumulate(0.75);
        show(sum);
        System.out.println(sum.getThenReset() + "/" + Double.doubleToRawLongBits(sum.get()));
        sum.accumulate(Double.POSITIVE_INFINITY);
        show(sum);
        sum.accumulate(Double.NEGATIVE_INFINITY);
        show(sum);
        sum.reset();
        System.out.println(Double.doubleToRawLongBits(sum.get()));

        DoubleAccumulator latest = new DoubleAccumulator((old, n) -> n, 1.25);
        latest.accumulate(Double.longBitsToDouble(0x7ff8000000000001L));
        System.out.println(Double.doubleToRawLongBits(latest.getThenReset()));
        System.out.println(latest.get());
    }
}
