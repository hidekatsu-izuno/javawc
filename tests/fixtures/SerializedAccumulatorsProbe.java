import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.io.Serializable;
import java.util.concurrent.atomic.DoubleAccumulator;
import java.util.concurrent.atomic.LongAccumulator;
import java.util.function.DoubleBinaryOperator;
import java.util.function.LongBinaryOperator;

public final class SerializedAccumulatorsProbe {
    private static final class Sum implements LongBinaryOperator, DoubleBinaryOperator, Serializable {
        private static final long serialVersionUID = 1L;
        public long applyAsLong(long a, long b) { return a + b; }
        public double applyAsDouble(double a, double b) { return a + b; }
    }

    public static void main(String[] args) throws Exception {
        if (args[0].equals("emit")) {
            Sum sum = new Sum();
            LongAccumulator longs = new LongAccumulator(sum, 37L);
            DoubleAccumulator doubles = new DoubleAccumulator(sum, -0.0);
            longs.accumulate(5000000000L);
            doubles.accumulate(1.25);
            ObjectOutputStream out = new ObjectOutputStream(System.out);
            out.writeObject(new Object[] {longs, doubles, longs, doubles, sum});
            out.flush();
            return;
        }
        Object[] data = (Object[]) new ObjectInputStream(System.in).readObject();
        LongAccumulator longs = (LongAccumulator) data[0];
        DoubleAccumulator doubles = (DoubleAccumulator) data[1];
        System.out.println((longs == data[2]) + "/" + (doubles == data[3]));
        System.out.println(longs.get() + "/" + doubles.get());
        longs.accumulate(-42L);
        doubles.accumulate(-2.5);
        System.out.println(longs.getThenReset() + "/" + doubles.getThenReset());
        System.out.println(longs.get() + "/" + Double.doubleToRawLongBits(doubles.get()));
    }
}
