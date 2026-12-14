import java.io.File;
import java.io.FilenameFilter;
import java.io.InputStream;
import java.lang.invoke.MethodHandles;
import java.lang.management.ManagementFactory;
import java.util.function.DoubleUnaryOperator;
import java.util.function.IntUnaryOperator;
import java.util.function.LongUnaryOperator;
import java.util.function.Supplier;
import java.util.function.ToIntFunction;

public class CrossImageCallbackProbe {
    private static final class AliasFile extends File {
        AliasFile() { super("original"); }
        @Override public String getName() { return "alias"; }
    }

    private static Object callback;

    static void register(Object value) { callback = value; }

    public static void main(String[] args) throws Exception {
        var lookup = MethodHandles.lookup();
        for (String resource : new String[]{"/base.bin", "/callback.bin"}) {
            try (InputStream in = CrossImageCallbackProbe.class.getResourceAsStream(resource)) {
                lookup.ensureInitialized(lookup.defineClass(in.readAllBytes()));
            }
        }
        var ints = (IntUnaryOperator) callback;
        var longs = (LongUnaryOperator) callback;
        var doubles = (DoubleUnaryOperator) callback;
        var state = (Supplier<?>) callback;
        var filter = (FilenameFilter) callback;
        @SuppressWarnings("unchecked")
        var checksum = (ToIntFunction<byte[]>) callback;
        File directory = new File("sample");
        byte[] bytes = { 3, 5, 7 };
        var compiler = ManagementFactory.getCompilationMXBean();
        long before = args.length == 0 ? 0 : compiler.getTotalCompilationTime();
        int first = ints.applyAsInt(4);
        long second = longs.applyAsLong(1L << 40);
        double third = doubles.applyAsDouble(2.5);
        boolean matched = filter.accept(directory, "sample");
        boolean absent = filter.accept(null, null);
        int sum = checksum.applyAsInt(bytes);
        // Only javawc accounts for synchronously compiled Wasm modules here.
        if (args.length != 0 && compiler.getTotalCompilationTime() != before) {
            throw new AssertionError("recompiled an exported virtual method");
        }
        System.out.println(first);
        System.out.println(second);
        System.out.println(third);
        System.out.println(matched + "/" + absent + "/" + sum + "/" + bytes[0]);
        // This subclass lives in the caller, so the callee must not use File.getName().
        System.out.println(filter.accept(new AliasFile(), "alias"));
        System.out.println(state.get());
        for (int input : new int[]{-1, -2}) {
            try {
                ints.applyAsInt(input);
                throw new AssertionError("missing callback exception");
            } catch (IllegalArgumentException expected) {
                System.out.println(expected.getMessage());
            }
        }
        System.out.println(ints.applyAsInt(7));
        System.out.println(state.get());
    }
}

class CallbackBase extends IllegalArgumentException implements LongUnaryOperator, FilenameFilter {
    protected int counter = 3;
    public long applyAsLong(long value) { return value + counter++; }
    public boolean accept(File dir, String name) {
        return dir != null && dir.getName().equals(name);
    }
}

final class ImageCallback extends CallbackBase implements IntUnaryOperator,
        DoubleUnaryOperator, Supplier<String>, ToIntFunction<byte[]> {
    static { CrossImageCallbackProbe.register(new ImageCallback()); }

    @Override public String getMessage() { return "override=" + counter; }

    public int applyAsInt(int value) {
        if (value == -2) throw this;
        if (value < 0) throw new IllegalArgumentException("negative");
        return counter += value;
    }

    public double applyAsDouble(double value) { return value * counter++; }
    public String get() { return "counter=" + counter; }
    public int applyAsInt(byte[] values) {
        int sum = 0;
        for (byte value : values) sum += value;
        values[0] = (byte) counter;
        return sum;
    }
}
