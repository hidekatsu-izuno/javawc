import java.io.InputStream;
import java.lang.invoke.MethodHandles;
import java.lang.management.ManagementFactory;
import java.util.function.IntUnaryOperator;
import java.util.function.LongPredicate;

public class CrossImageDefaultProbe {
    private static Object instance;

    static void register(Object value) { instance = value; }

    public static void main(String[] args) throws Exception {
        var lookup = MethodHandles.lookup();
        for (String resource : new String[]{"root", "more", "impl"}) {
            try (InputStream in = CrossImageDefaultProbe.class.getResourceAsStream("/" + resource + ".bin")) {
                lookup.ensureInitialized(lookup.defineClass(in.readAllBytes()));
            }
        }
        var first = (IntUnaryOperator) instance;
        var second = (LongPredicate) instance;
        var compiler = ManagementFactory.getCompilationMXBean();
        long before = compiler.getTotalCompilationTime();
        int low = first.applyAsInt(0);
        int high = first.applyAsInt(1);
        boolean other = second.test(123L);
        LongPredicate complement = second.negate();
        if (args.length != 0 && compiler.getTotalCompilationTime() != before) {
            throw new AssertionError("recompiled a default method");
        }
        System.out.println(low + "/" + high + "/" + other);
        System.out.println(complement.test(0L) + "/" + complement.test(123L));
    }
}

interface RootOperator extends IntUnaryOperator {
    default int applyAsInt(int x) { return x + 1; }
}

interface MoreSpecific extends RootOperator {
    @Override default int applyAsInt(int x) { return x + 10; }
}

final class DynamicOperators implements RootOperator, MoreSpecific, LongPredicate {
    static { CrossImageDefaultProbe.register(new DynamicOperators()); }
    @Override public boolean test(long x) { return x == 123L; }
}
