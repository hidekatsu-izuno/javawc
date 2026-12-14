import java.util.Map;
import java.util.regex.MatchResult;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

public class RegexNamesProbe {
    static class Custom implements MatchResult {
        public int groupCount() { return 1; }
        public int start() { return 0; }
        public int end() { return 7; }
        public String group() { return "test123"; }
        public int start(int i) { return i == 1 ? 4 : 0; }
        public int end(int i) { return end(); }
        public String group(int i) { return group().substring(start(i)); }
        public Map<String, Integer> namedGroups() { return Map.of("n", 1); }
    }

    static void check(Map<String, Integer> groups) {
        System.out.println(groups.size() + "/" + groups.get("key") + "/" + groups.get("v2"));
        try {
            groups.put("new", 7);
            throw new AssertionError("mutable");
        } catch (UnsupportedOperationException expected) {
            System.out.println("unmodifiable");
        }
    }

    public static void main(String[] args) {
        Pattern p = Pattern.compile("(?<key>[a-z]+)(=)(?<v2>[0-9]+)?");
        check(p.namedGroups());
        Matcher matcher = p.matcher("x= y=123");
        check(matcher.namedGroups());
        matcher.find();
        MatchResult result = matcher.toMatchResult();
        matcher.usePattern(Pattern.compile("(?<next>[0-9]+)"));
        System.out.println(matcher.namedGroups().get("next"));
        check(result.namedGroups());
        System.out.println(result.group("key") + "/" + result.start("v2") + "/" + result.end("v2"));
        check(Pattern.compile("(?<key>x)", Pattern.LITERAL).namedGroups());
        MatchResult streamed = p.matcher("a=1").results().findFirst().get();
        check(streamed.namedGroups());
        MatchResult custom = new Custom();
        System.out.println(custom.start("n") + "/" + custom.end("n") + "/" + custom.group("n"));
        try {
            custom.group("other");
            throw new AssertionError("missing name");
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        try {
            custom.start(null);
            throw new AssertionError("null name");
        } catch (NullPointerException expected) {
            System.out.println(expected.getMessage());
        }
    }
}
