import java.util.regex.MatchResult;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.regex.PatternSyntaxException;

public final class RegexProbe {
    private static void scan(String title, String expression, String text) {
        Matcher matcher = Pattern.compile(expression).matcher(text);
        StringBuilder data = new StringBuilder();
        while (matcher.find()) {
            data.append(matcher.start()).append('-').append(matcher.end());
            for (int group = 1; group <= matcher.groupCount(); group++) {
                data.append('/').append(matcher.start(group)).append('-').append(matcher.end(group));
            }
            data.append(' ');
        }
        System.out.println(title + " " + data);
    }

    private static void list(String title, String[] values) {
        StringBuilder data = new StringBuilder();
        for (String value : values) data.append('[').append(value).append(']');
        System.out.println(title + " " + values.length + " " + data);
    }

    private static void error(String expression) {
        try {
            Pattern.compile(expression);
            System.out.println("accepted " + expression);
        } catch (PatternSyntaxException syntax) {
            System.out.println("syntax " + syntax.getDescription() + " " + syntax.getIndex()
                + " " + syntax.getPattern());
        }
    }

    public static void main(String[] args) {
        scan("capture", "(?<left>[a-z]+)(?:=(\\d+))?", "a=12 b cc=3456");
        scan("choice", "(a|ab)c", "abc ac");
        scan("reluctant", "a(.*?)(b+)", "a12bbb a34b");
        scan("look", "(?<=\\d{2})([a-z]+)(?![a-z])", "1no 23yes 42again");
        scan("refs", "(?<word>[a-z]+):\\k<word>|(\\d+)=(\\3)", "a:a nope:no 23=23");
        scan("numbered refs", "(\\d+)=(\\1)", "23=23 12=13");
        scan("prior capture", "(a|\\1b)+", "ababb");
        scan("intersection", "[a-z&&[^aeiou]]+", "abcde xyz");
        scan("utf16", ".", "\ud83d\udcbb-\ud800-x\udc00");
        scan("empty", "a*?", "a\ud83d\udcbb");
        scan("surrogate-escape", "\\uD83D\\uDCBB", "a\ud83d\udcbbbc");
        scan("lines", "(?m)^.*$", "a\r\nb\u2028c\n");
        scan("linebreak", "\\R", "a\r\nb\u2028c\r");
        scan("scoped flags", "(?i:a)(?-i:b)", "Ab aB ab AB");
        scan("quoted repeat", "\\Q.a+\\E+", "x.a+++");
        scan("zero repeat", "(a?){3}b", "b ab");
        if (args.length != 0) scan("grapheme", "\\X", "e\u0301 \ud83c\uddef\ud83c\uddf5 \ud83d\udc69\u200d\ud83d\udcbb");
        System.out.println("repeats " + Pattern.matches("(?>a*)a", "aaa")
            + " " + Pattern.matches("a*+a", "aaa") + " " + Pattern.matches("a*a", "aaa"));
        System.out.println("multiline " + Pattern.compile("(?m)foo").flags()
            + " " + Pattern.compile("(?U)\\w").flags());
        System.out.println("flags " + Pattern.compile("\\w").matcher("é").matches()
            + " " + Pattern.compile("\\w", Pattern.UNICODE_CHARACTER_CLASS).matcher("é").matches()
            + " " + Pattern.compile("k", Pattern.CASE_INSENSITIVE | Pattern.UNICODE_CASE).matcher("K").matches()
            + " " + Pattern.compile("a.b", Pattern.LITERAL).matcher("a.b").matches());
        String quoted = "c[\\E]+\\Q";
        System.out.println("quote " + Pattern.matches(Pattern.quote(quoted), quoted)
            + " " + Matcher.quoteReplacement("$a\\b"));

        Matcher region = Pattern.compile("(?<=x)(?<one>a)").matcher("xa xa");
        region.region(1, 2);
        System.out.println("transparent " + region.find() + " " + region.useTransparentBounds(true).find()
            + " " + region.start("one") + " " + region.end("one") + " " + region.group("one"));
        Matcher bounded = Pattern.compile("^a$").matcher("xaQ").region(1, 2);
        System.out.println("anchors " + bounded.matches() + " " + bounded.useAnchoringBounds(false).matches());
        bounded.useAnchoringBounds(true).reset("ababa");
        System.out.println("find-at " + bounded.pattern().pattern() + " " + bounded.regionStart()
            + " " + bounded.regionEnd() + " " + bounded.find(2));
        Matcher tail = Pattern.compile("foo$").matcher("foo");
        System.out.println("end " + tail.find() + " " + tail.hitEnd() + " " + tail.requireEnd());

        StringBuilder live = new StringBuilder("a.12");
        Matcher snapshot = Pattern.compile("[a-z](\\.)(\\d+)").matcher(live);
        snapshot.find();
        MatchResult first = snapshot.toMatchResult();
        live.append(" c.56");
        snapshot.reset();
        snapshot.find(5);
        System.out.println("snapshot " + first.group() + " " + first.start(2) + " " + first.end()
            + " " + snapshot.group() + " " + snapshot.start(2) + " " + snapshot.end());
        snapshot.usePattern(Pattern.compile("\\w+")).reset("xyz");
        System.out.println("pattern change " + snapshot.matches() + " " + snapshot.groupCount());

        System.out.println("replace " + Pattern.compile("(?<key>[a-z]+)=(\\d+)").matcher("a=12 b=3")
            .replaceAll("${key}:$2/$0/\\$"));
        System.out.println("replace-one " + Pattern.compile("(-)").matcher("a-b-c").replaceFirst("<$1>"));
        Matcher parts = Pattern.compile("(\\d+)").matcher("a12b34c");
        StringBuffer target = new StringBuffer("prefix:");
        while (parts.find()) parts.appendReplacement(target, "($1)");
        System.out.println("append " + (parts.appendTail(target) == target) + " " + target);
        String unchanged = new String("unchanged");
        System.out.println("no replacement " + (unchanged == unchanged.replaceAll("[0-9]+", null)));
        System.out.println("string-regex " + "abab".matches("(ab)\\1")
            + " " + "a12b34".replaceFirst("(\\d+)", "<$1>")
            + " " + "a12b34".replaceAll("(\\d+)", "<$1>"));
        list("split-zero", Pattern.compile("[,:]+").split("a,,b:c,"));
        list("split-keep", Pattern.compile(",").split(",a,,", -1));
        list("split-limit", Pattern.compile(",").split("a,b,c", 2));
        list("split-zero-width", Pattern.compile("(?=b)").split("abc"));
        list("string-split", "ab12c34".split("(?<=\\d)(?=[a-z])", -1));
        list("split-empty", Pattern.compile(",").split(""));
        error("(");
        error("[abc");
        error("a{3,2}");
        error("\\y");
        try {
            Pattern.compile("x").matcher("y").group();
        } catch (IllegalStateException expected) {
            System.out.println("no match " + expected.getMessage());
        }
    }
}
