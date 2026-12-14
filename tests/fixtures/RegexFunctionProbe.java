import java.util.ConcurrentModificationException;
import java.util.function.Function;
import java.util.regex.MatchResult;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

public class RegexFunctionProbe {
    @SuppressWarnings({"rawtypes", "unchecked"})
    public static void main(String[] args) {
        Pattern fields = Pattern.compile("(?<key>[a-z]+)=(\\d+)");
        Matcher m = fields.matcher("a=11 b=222 c=3").region(5, 10);
        System.out.println(m.replaceAll(r -> {
            if (r != m) throw new AssertionError("expected live matcher");
            return "<" + r.start() + ":$2:${key}>";
        }));
        try {
            m.group();
            throw new AssertionError("still matched");
        } catch (IllegalStateException expected) {
            System.out.println("exhausted");
        }
        System.out.println(m.replaceFirst(r -> Matcher.quoteReplacement("$" + r.group(2) + "\\")));
        System.out.println(m.group() + "/" + m.find() + "/" + m.group());
        System.out.println(Pattern.compile("").matcher("ab").replaceAll(r -> "-" + r.start()));
        String input = "no matches";
        System.out.println(input == fields.matcher(input).replaceAll(r -> {
            throw new AssertionError("unexpected callback");
        }));
        try {
            m.replaceAll(r -> { m.reset(); return ""; });
            throw new AssertionError("mutation");
        } catch (ConcurrentModificationException expected) {
            System.out.println("changed");
        }
        try {
            m.replaceFirst(r -> { throw new IllegalArgumentException("callback"); });
            throw new AssertionError("callback exception");
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        try {
            m.replaceFirst(r -> null);
            throw new AssertionError("null result");
        } catch (NullPointerException expected) {
            System.out.println("null result");
        }
        try {
            fields.matcher("").replaceAll((Function<MatchResult, String>) null);
            throw new AssertionError("null function");
        } catch (NullPointerException expected) {
            System.out.println("null function");
        }
        try {
            m.replaceAll(r -> "$9");
            throw new AssertionError("bad group");
        } catch (IndexOutOfBoundsException expected) {
            System.out.println("bad group");
        }
        try {
            m.replaceFirst((Function) r -> 1);
            throw new AssertionError("bad type");
        } catch (ClassCastException expected) {
            System.out.println("bad type");
        }
    }
}
