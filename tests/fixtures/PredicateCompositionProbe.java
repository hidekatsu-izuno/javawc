import java.lang.reflect.Method;
import java.util.function.BiPredicate;
import java.util.function.DoublePredicate;
import java.util.function.IntPredicate;
import java.util.function.LongPredicate;
import java.util.function.Predicate;

public class PredicateCompositionProbe {
    private static final StringBuilder calls = new StringBuilder();

    public static class Delegating implements Predicate<String> {
        public boolean test(String value) {
            calls.append('d');
            return !value.isEmpty();
        }

        @Override
        public Predicate<String> and(Predicate<? super String> other) {
            calls.append('o');
            return Predicate.super.and(other);
        }

        @Override
        public Predicate<String> negate() {
            return value -> "override".equals(value);
        }
    }

    public static class Asymmetric {
        @Override
        public boolean equals(Object other) {
            return "hit".equals(other);
        }
    }

    private static boolean check(char tag, boolean result) {
        calls.append(tag);
        return result;
    }

    private static void print(boolean result) {
        System.out.println(result + "|" + calls.toString());
        calls.setLength(0);
    }

    public static void main(String[] args) throws Exception {
        Predicate<String> left = value -> check('L', value.startsWith("a"));
        Predicate<CharSequence> right = value -> check('R', value.length() > 1);
        print(left.and(right).test("b"));
        print(left.and(right).test("ab"));
        print(left.or(right).test("ab"));
        print(left.or(right).test("bc"));
        print(left.negate().test("b"));

        Predicate<String> override = new Delegating();
        print(override.and(right).test("xy"));
        IllegalStateException sentinel = new IllegalStateException("left");
        Predicate<String> fails = value -> { throw sentinel; };
        try {
            fails.and(right).test("xx");
        } catch (IllegalStateException failure) {
            print(failure == sentinel);
        }
        try {
            left.and(null);
        } catch (NullPointerException expected) {
            System.out.println("null and");
        }
        try {
            left.or(null);
        } catch (NullPointerException expected) {
            System.out.println("null or");
        }

        Asymmetric target = new Asymmetric();
        Predicate<Object> same = Predicate.isEqual(target);
        System.out.println(same.test("hit") + "|" + same.test(target) + "|" + same.test(null));
        System.out.println(Predicate.isEqual(null).test(null) + "|" + Predicate.isEqual(null).test("hit"));

        BiPredicate<String, Integer> pair = (name, limit) -> check('B', name.length() >= limit);
        BiPredicate<Object, Number> any = (value, number) -> check('A', number.intValue() < 3);
        print(pair.and(any).test("wxyz", 4));
        print(pair.or(any).negate().test("x", 3));
        IntPredicate ints = value -> check('i', value >= 0);
        LongPredicate longs = value -> check('j', value < 0L);
        DoublePredicate doubles = value -> check('f', Double.isNaN(value));
        print(ints.and(value -> check('I', value < 4)).test(Integer.MIN_VALUE));
        print(longs.or(value -> check('J', value > 2L)).test(Long.MAX_VALUE));
        print(doubles.or(value -> check('F', value == 0.0)).test(Double.NaN));

        Method and = Predicate.class.getMethod("and", Predicate.class);
        System.out.println(and.isDefault() + "|" + and.toGenericString());
        System.out.println(BiPredicate.class.getMethod("negate").toGenericString());
        try {
            Method not = Predicate.class.getMethod("not", Predicate.class);
            System.out.println(not.toGenericString());
        } catch (NoSuchMethodException expected) {
            System.out.println("not unavailable");
        }
    }
}
