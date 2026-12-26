import java.util.regex.MatchResult;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

public class RegexEdgeProbe {
    public static void main(String[] args) {
        // 1. Fast path: matches() + group(i) + start(i)/end(i) + groupCount()
        Pattern log = Pattern.compile(
            "^(\\d{4}-\\d{2}-\\d{2})T(\\d{2}:\\d{2}:\\d{2})\\s+(\\w+)\\s+req=(\\d+)\\s+ms=(\\d+)\\s+path=([/a-z0-9_-]+)$");
        Matcher m = log.matcher("2026-12-24T07:05:14 WARN req=100042 ms=123 path=/api/v1/items");
        System.out.println("matches=" + m.matches()
            + " gc=" + m.groupCount()
            + " g0=" + m.group()
            + " g1=" + m.group(1) + "[" + m.start(1) + "," + m.end(1) + "]"
            + " g5=" + m.group(5)
            + " g6=" + m.group(6));

        // 2. Failed matches() followed by IllegalStateException on group()
        Matcher nomatch = log.matcher("not a log line");
        System.out.println("nomatch=" + nomatch.matches());
        try {
            nomatch.group(1);
            System.out.println("ERROR: expected ISE");
        } catch (IllegalStateException e) {
            System.out.println("nomatch_ise=OK");
        }

        // 3. OOB group index
        try {
            m.group(99);
            System.out.println("ERROR: expected IOOBE");
        } catch (IndexOutOfBoundsException e) {
            System.out.println("oob_group=OK");
        }

        // 4. Optional unmatched group returns null, start/end = -1
        Pattern opt = Pattern.compile("(foo)(bar)?(baz)");
        Matcher om = opt.matcher("foobaz");
        System.out.println("opt=" + om.matches()
            + " g1=" + om.group(1)
            + " g2=" + om.group(2) + "[" + om.start(2) + "," + om.end(2) + "]"
            + " g3=" + om.group(3));

        // 5. Repeated find() on fast path -> lazy materialization on 2nd find()
        Pattern digits = Pattern.compile("(\\d+)");
        Matcher dm = digits.matcher("a10 b200 c3000");
        StringBuilder found = new StringBuilder();
        while (dm.find()) {
            found.append(dm.group(1)).append("@").append(dm.start()).append("-").append(dm.end()).append(";");
        }
        System.out.println("finds=" + found);

        // 6. reset() and reset(CharSequence)
        dm.reset();
        System.out.println("reset_find1=" + dm.find() + ":" + dm.group(1));
        dm.reset("x99 y88");
        System.out.println("reset_str=" + dm.find() + ":" + dm.group(1) + "," + dm.find() + ":" + dm.group(1));

        // 7. Fast matches() followed by slow-path methods (hitEnd, requireEnd, toMatchResult, region, lookingAt)
        Matcher fm = digits.matcher("12345");
        System.out.println("fm_matches=" + fm.matches()
            + " hitEnd=" + fm.hitEnd()
            + " reqEnd=" + fm.requireEnd());
        MatchResult mr = fm.toMatchResult();
        System.out.println("mr=" + mr.group(1) + "[" + mr.start(1) + "," + mr.end(1) + "]");

        // 8. region() and lookingAt()
        Matcher rm = digits.matcher("abc123def456");
        rm.region(3, 9);
        System.out.println("region_lookingAt=" + rm.lookingAt() + ":" + rm.group(1));
        rm.region(3, 12);
        System.out.println("region_find1=" + rm.find() + ":" + rm.group(1) + " find2=" + rm.find() + ":" + rm.group(1));

        // 9. Named groups after fast match
        Pattern named = Pattern.compile("(?<key>[a-z]+)=(?<val>\\d+)");
        Matcher nm = named.matcher("count=42");
        System.out.println("named=" + nm.matches() + " key=" + nm.group("key") + " val=" + nm.group("val"));

        // 10. Non-String CharSequence (StringBuilder)
        StringBuilder sb = new StringBuilder("k=77");
        Matcher sbm = named.matcher(sb);
        System.out.println("sb=" + sbm.matches() + " key=" + sbm.group("key") + " val=" + sbm.group("val"));

        // 11. Non-ASCII Unicode input + surrogate pairs
        Pattern uni = Pattern.compile("([\\p{L}]+):(\\d+)");
        Matcher um = uni.matcher("日本語:987");
        System.out.println("uni=" + um.matches() + " g1=" + um.group(1) + " g2=" + um.group(2));

        // 12. replaceAll / appendReplacement / appendTail / usePattern
        Matcher repm = digits.matcher("a1 b22 c333");
        System.out.println("replaceAll=" + repm.replaceAll("[$1]"));
        repm.reset();
        StringBuilder out = new StringBuilder();
        while (repm.find()) {
            repm.appendReplacement(out, "<" + repm.group(1) + ">");
        }
        repm.appendTail(out);
        System.out.println("appendRep=" + out);
        repm.usePattern(Pattern.compile("[a-z]+"));
        repm.reset();
        System.out.println("usePattern=" + repm.find() + ":" + repm.group());
    }
}
