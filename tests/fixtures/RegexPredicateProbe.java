import java.util.Arrays;
import java.util.function.Predicate;
import java.util.regex.Pattern;

public final class RegexPredicateProbe {
    @SuppressWarnings({"rawtypes", "unchecked"})
    public static void main(String[] args) throws Exception {
        System.out.println(Pattern.class.getMethod("asPredicate").getGenericReturnType().getTypeName());
        try {
            System.out.println(Pattern.class.getMethod("asMatchPredicate").getGenericReturnType().getTypeName());
        } catch (NoSuchMethodException old) {
            System.out.println("absent");
        }
        Predicate<String> number = Pattern.compile("[0-9]+").asPredicate();
        for (String value : new String[]{"", "１２", "abc", "a17b", "1", "💻42", "1"}) {
            System.out.println(number.test(value));
        }
        System.out.println(Arrays.asList("a", "42", "id=3", "x", "z1").stream().filter(number).count());
        System.out.println(number.negate().test("abc"));
        System.out.println(number.and(s -> s.length() == 1).test("a17b"));
        try {
            number.test(null);
            throw new AssertionError();
        } catch (NullPointerException expected) {
            System.out.println("null");
        }
        try {
            ((Predicate) number).test(new StringBuilder("17"));
            throw new AssertionError();
        } catch (ClassCastException expected) {
            System.out.println("cast");
        }
    }
}
