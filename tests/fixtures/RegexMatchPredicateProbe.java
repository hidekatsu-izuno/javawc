import java.util.Arrays;
import java.util.function.Predicate;
import java.util.regex.Pattern;

public final class RegexMatchPredicateProbe {
    public static void main(String[] args) {
        Pattern pattern = Pattern.compile("a|ab");
        Predicate<String> full = pattern.asMatchPredicate();
        Predicate<String> partial = pattern.asPredicate();
        for (String value : new String[]{"a", "ab", "abc", "ba", "", "💻ab", "ab"}) {
            System.out.println(full.test(value) + "/" + partial.test(value));
        }
        System.out.println(Arrays.asList("a", "ab", "abc", "ba").stream().filter(full).count());
        System.out.println(full.or(Pattern.compile("z+").asMatchPredicate()).test("zz"));
        System.out.println(Pattern.compile("").asMatchPredicate().test(""));
    }
}
