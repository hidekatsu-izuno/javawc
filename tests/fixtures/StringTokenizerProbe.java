import java.util.Enumeration;
import java.util.StringTokenizer;

public final class StringTokenizerProbe {
    private static void drain(Enumeration<?> tokens) {
        while (tokens.hasMoreElements()) {
            String token = (String) tokens.nextElement();
            for (int i = 0; i < token.length(); i++) {
                System.out.print((int) token.charAt(i) + " ");
            }
            System.out.println();
        }
    }

    private static void failure(Runnable operation) {
        try {
            operation.run();
        } catch (RuntimeException failure) {
            System.out.println(failure.getClass().getSimpleName() + " " + failure.getMessage());
        }
    }

    private static final class Subclass extends StringTokenizer {
        Subclass() {
            super("a:b");
        }

        @Override public boolean hasMoreTokens() {
            return false;
        }

        @Override public String nextToken() {
            return "[" + super.nextToken() + "]";
        }
    }

    public static void main(String[] args) {
        StringTokenizer words = new StringTokenizer("  alpha\rbravo\tcharlie\ndelta\fecho ");
        System.out.println(words.countTokens() + " " + words.hasMoreTokens() + " " + words.countTokens());
        drain(words);
        failure(words::nextToken);

        for (String separators : new String[] {"、", "、。", "、。;界", "、🦀", "、\ud83e"}) {
            for (boolean keep : new boolean[] {false, true}) {
                StringTokenizer mixed = new StringTokenizer("、a🦀、。b;界、", separators, keep);
                System.out.println(mixed.countTokens());
                System.out.println(mixed.hasMoreTokens());
                System.out.println(mixed.countTokens());
                drain(mixed);
            }
        }

        String whole = new String("undivided");
        System.out.println(new StringTokenizer(whole, "").nextToken() == whole);
        StringTokenizer changing = new StringTokenizer(",left:left;right", ",");
        System.out.println(changing.hasMoreTokens() + " " + changing.nextToken(":"));
        System.out.println(changing.countTokens() + " " + changing.nextToken(";") + " " + changing.nextToken());

        StringTokenizer unconsumed = new StringTokenizer(",,", ",");
        System.out.println(unconsumed.hasMoreTokens() + " " + unconsumed.nextToken(""));

        drain(new StringTokenizer("a\ud83d\ude00\ud83d,b\ud83d\ude00c", "\ud83d\ude00,\ud83d", true));
        drain(new StringTokenizer("a\ud83d\ude00,\ud83db", "\ud83d,", false));
        drain(new StringTokenizer("a\ud83d\ude00\ude00b", "\ude00", true));

        for (boolean keep : new boolean[]{false, true}) {
            StringTokenizer mixed = new StringTokenizer(",,🦀;a,,b;名;;", ",;,", keep);
            while (mixed.hasMoreTokens()) {
                System.out.println(mixed.countTokens() + "/" + mixed.countTokens() + "/" + mixed.nextToken());
            }
            System.out.println(mixed.countTokens());
        }
        StringTokenizer switched = new StringTokenizer(",,abc🦀x;y", ",,");
        System.out.println(switched.hasMoreTokens() + "/" + switched.nextToken("🦀"));
        System.out.println(switched.hasMoreTokens() + "/" + switched.nextToken("🦀;"));
        System.out.println(switched.nextToken(",;") + "/" + switched.countTokens());

        StringTokenizer invalid = new StringTokenizer("left right", null);
        failure(invalid::countTokens);
        failure(invalid::hasMoreTokens);
        System.out.println(invalid.nextToken(" "));
        failure(() -> invalid.nextToken(null));
        failure(invalid::nextToken);
        System.out.println(invalid.nextToken(" "));
        System.out.println(new StringTokenizer("", null).countTokens());
        failure(new StringTokenizer("", null)::hasMoreTokens);
        failure(() -> new StringTokenizer(null));

        Subclass sub = new Subclass();
        System.out.println(sub.hasMoreElements() + " " + sub.nextToken(":") + " " + sub.nextElement());
    }
}
