import java.util.ConcurrentModificationException;
import java.util.Iterator;
import java.util.regex.MatchResult;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.stream.Collectors;
import java.util.stream.Stream;

public class RegexResultsProbe {
    public static void main(String[] args) {
        Pattern pattern = Pattern.compile("([a-z])=(\\d+)");
        Matcher matcher = pattern.matcher("a=1 b=22 c=333");
        Stream<MatchResult> results = matcher.results();
        System.out.println(matcher.find() + "/" + matcher.group());
        MatchResult next = results.findFirst().get();
        System.out.println(next.start() + "/" + next.end() + "/" + next.group(2));
        System.out.println(matcher.find() + "/" + matcher.group() + "/" + next.group());
        System.out.println(matcher.reset().region(3, 9).results().map(MatchResult::group).collect(Collectors.joining("|")));
        System.out.println(matcher.reset().results().map(r -> r.group(1)).collect(Collectors.joining("|")));
        System.out.println(Pattern.compile("").matcher("ab").results().map(r -> String.valueOf(r.start())).collect(Collectors.joining("|")));
        System.out.println(Pattern.compile("no").matcher("abc").results().count());
        Iterator<MatchResult> it = matcher.reset().results().iterator();
        System.out.println(it.next().group());
        matcher.reset();
        try {
            it.next();
            throw new AssertionError("expected concurrent modification");
        } catch (ConcurrentModificationException expected) {
            System.out.println("changed");
        }
        Stream<MatchResult> deferred = matcher.results();
        matcher.reset("z=456");
        System.out.println(deferred.findFirst().get().group());
    }
}
