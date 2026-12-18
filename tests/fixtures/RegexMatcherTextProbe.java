import java.util.regex.Matcher;
import java.util.regex.Pattern;

public class RegexMatcherTextProbe {
    static class Input implements CharSequence {
        String value = "x12y";
        int slices;
        boolean reject;
        public int length() { return value.length(); }
        public char charAt(int index) { return value.charAt(index); }
        public CharSequence subSequence(int start, int end) {
            slices++;
            if (reject) throw new IllegalStateException("slice " + start + "-" + end);
            return value.substring(start, end);
        }
        public String toString() { return value; }
    }

    static void show(Matcher matcher) {
        System.out.println(matcher.toString());
        System.out.println((Object) matcher);
    }

    public static void main(String[] args) throws Exception {
        System.out.println(Matcher.class.getDeclaredMethod("toString").getDeclaringClass().getName());
        Pattern pattern = Pattern.compile("(?<n>[0-9]+)(z)?");
        Matcher matcher = pattern.matcher("😀12c34z");
        show(matcher);
        matcher.region(2, 7);
        show(matcher);
        while (matcher.find()) {
            show(matcher);
            System.out.println(matcher.start() + "/" + matcher.end() + "/" + matcher.group(2));
        }
        show(matcher);
        matcher.reset();
        matcher.find();
        matcher.usePattern(Pattern.compile("c"));
        show(matcher);
        matcher.find();
        show(matcher);
        matcher.usePattern(Pattern.compile("")).reset("abc").find();
        show(matcher);

        Input input = new Input();
        matcher.usePattern(pattern).reset(input).find();
        System.out.println(matcher.group() + "/" + matcher.group("n") + "/" + matcher.group(2));
        System.out.println(input.slices);
        input.value = "x87y";
        show(matcher);
        System.out.println(input.slices);
        input.reject = true;
        try {
            show(matcher);
        } catch (IllegalStateException error) {
            System.out.println(error.getMessage());
        }
        System.out.println(matcher.start() + "/" + matcher.end());
        StringBuilder buffer = new StringBuilder("x123");
        matcher.reset(buffer).find();
        java.util.regex.MatchResult snapshot = matcher.toMatchResult();
        buffer.setCharAt(1, '9');
        show(matcher);
        System.out.println(snapshot.group() + "/" + snapshot.group(1));
        buffer.setLength(1);
        try {
            show(matcher);
        } catch (IndexOutOfBoundsException error) {
            System.out.println(error.getClass().getName());
        }
    }
}
