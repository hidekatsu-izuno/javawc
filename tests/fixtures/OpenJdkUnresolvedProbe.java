import java.math.BigDecimal;
import java.net.URI;
import java.time.Instant;
import java.time.temporal.ChronoUnit;
import java.util.Collections;
import java.util.PriorityQueue;
import java.util.UUID;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.stream.Stream;

public class OpenJdkUnresolvedProbe {
    static int failures;

    static void check(int id, boolean ok) {
        if (!ok) failures++;
        System.out.println("JDK-" + id + (ok ? " PASS" : " FAIL"));
    }

    static boolean invalidUuid(String text) {
        try {
            UUID.fromString(text);
            return false;
        } catch (IllegalArgumentException expected) {
            return true;
        }
    }

    static void identifiers() {
        check(8165199, invalidUuid("4d4d8f-3b3b81-44f3-968d-d1c1a48b4ac8"));
        check(8216407, invalidUuid("1-2-3-4-5"));
        check(8257635, invalidUuid("+0000000-0000-0000-0000-000000000000")
                && invalidUuid("００００００００-0000-0000-0000-000000000000")
                && invalidUuid("00000000-0000-0000-0000-000000000000-"));
        String id = "4d4d8f3b-3b81-44f3-968d-d1c1a48b4ac8";
        if (!UUID.fromString("4D4D8F3B-3B81-44F3-968D-D1C1A48B4AC8").toString().equals(id))
            throw new AssertionError();
        try {
            URI uri = URI.create("http://[fe80::1%p2p-p2p-24]/");
            check(8199396, "[fe80::1%p2p-p2p-24]".equals(uri.getHost()));
        } catch (IllegalArgumentException e) {
            check(8199396, false);
        }
    }

    static void queue() {
        if (new PriorityQueue<Integer>(Collections.singletonList(17)).remove() != 17)
            throw new AssertionError();
        try {
            new PriorityQueue<Object>(Collections.singletonList(new Object()));
            check(8390157, false);
        } catch (ClassCastException expected) {
            check(8390157, true);
        }
    }

    static void time() {
        Instant start = Instant.ofEpochSecond(0, 999999999);
        Instant end = Instant.ofEpochSecond(9223372036855L);
        try {
            start.until(Instant.MAX, ChronoUnit.MICROS);
            throw new AssertionError();
        } catch (ArithmeticException expected) {
            // The final result itself is too large.
        }
        try {
            check(8199095, start.until(end, ChronoUnit.MICROS) == 9223372036854000000L
                    && ChronoUnit.MICROS.between(end, start) == -9223372036854000000L);
        } catch (ArithmeticException overflow) {
            check(8199095, false);
        }
    }

    static void regex(int release) {
        check(8394579, Pattern.compile("(?<=\\x{1F600})<").matcher("😀<").find());
        if (release == 25) {
            check(8394795, Pattern.compile("$").matcher("\r\na").region(1, 2).lookingAt());
            check(8399586, !Pattern.matches("[a&&[a]b&&c]", "a"));
            Matcher captures = Pattern.compile("(?:(a))*$").matcher("aaab");
            check(8381696, captures.find() && captures.group(1) == null);
        }
        if (release >= 17) {
            check(8396961, Pattern.matches(".?\\b{g}b", "ab")
                    && !Pattern.matches("..\\b{g}.", "ab\u0301"));
            if (!Pattern.matches("\\X\\b{g}\\X", "🇯🇵🇺🇸")
                    || Pattern.matches(".\\b{g}.", "🇯🇵")
                    || Pattern.matches("..\\b{g}.", "👩‍💻"))
                throw new AssertionError();
            check(8394894, !Pattern.compile(".\\b{g}").matcher("ab\u0301").region(1, 3).lookingAt());
        }
        if (release >= 21) {
            check(8394801, Pattern.matches("\\X\\b{g}\\X", "a\uD805\uDF20")
                    && Pattern.matches("\\X\\b{g}\\X", "a\uD805\uDF21"));
            check(8384137, !Pattern.compile("\\b").matcher("漢\u030c").find());
        }
    }

    public static void main(String[] args) {
        identifiers();
        time();
        queue();
        regex(Integer.parseInt(args[0]));
        check(8223933, Stream.of(new BigDecimal("0.0"), new BigDecimal("0.00"),
                new BigDecimal("0.0")).sorted().distinct().count() == 2);
        if (failures != 0) throw new AssertionError(failures);
    }
}
