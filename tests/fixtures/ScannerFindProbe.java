import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.nio.CharBuffer;
import java.nio.charset.StandardCharsets;
import java.util.Scanner;
import java.util.regex.MatchResult;
import java.util.regex.Pattern;

public class ScannerFindProbe {
    static final class Fragments implements Readable {
        final String[] data;
        int reads;
        boolean fail;
        Fragments(String... input) { data = input; }
        public int read(CharBuffer out) throws IOException {
            int n = reads++;
            if (n >= data.length) {
                if (fail) throw new IOException("failed");
                return -1;
            }
            out.put(data[n]);
            return data[n].length();
        }
    }

    static void text() {
        Scanner s = new Scanner("a:id=12345;next\r\nx42 end").useDelimiter(";");
        Pattern pair = Pattern.compile("(id)=(\\d+)");
        System.out.println(s.findWithinHorizon(pair, 5));
        System.out.println(s.findWithinHorizon(pair, 8));
        MatchResult saved = s.match();
        System.out.println(saved.start() + "/" + saved.end() + "/" + saved.group(2));
        System.out.println(s.findWithinHorizon("(?<=3)45(?=;)", 2));
        System.out.println(s.findInLine("42"));
        try {
            s.match();
        } catch (IllegalStateException expected) {
            System.out.println("invalidated");
        }
        System.out.println(s.findInLine(Pattern.compile("[a-z]+")));
        System.out.println(s.findInLine("") + "/[" + s.nextLine() + "]");
        System.out.println(s.findWithinHorizon("x(\\d+)", 0) + "/" + s.match().group(1));
        System.out.println(s.nextLine() + "/" + saved.group(1));
        System.out.println(s.findWithinHorizon("", 0) + "/" + s.findInLine(""));
        Scanner lines = new Scanner("\nfirst\u2028second\u0085third");
        System.out.println(lines.findInLine(".+") + "/[" + lines.nextLine() + "]");
        System.out.println(lines.findInLine("second"));
        System.out.println(lines.nextLine() + "/" + lines.findInLine("second") + "/" + lines.nextLine());
        System.out.println(lines.findInLine(".+") + "/" + lines.findInLine(".*"));
    }

    static void streams() {
        Fragments input = new Fragments("ab", "12", "345", "6 ", "tail\r", "\nnext");
        Scanner s = new Scanner(input);
        System.out.println(s.findWithinHorizon("z", 2) + "/" + input.reads);
        System.out.println(s.findWithinHorizon("\\d+", 5) + "/" + input.reads);
        System.out.println(s.findWithinHorizon("\\d+", 0) + "/" + input.reads);
        System.out.println(s.findInLine("tail") + "/" + input.reads);
        System.out.println("[" + s.nextLine() + "]/" + s.findInLine("next"));
        Fragments more = new Fragments("abc", "d");
        Scanner edge = new Scanner(more);
        System.out.println(edge.findWithinHorizon("abc$", 3) + "/" + more.reads);
        System.out.println(edge.findWithinHorizon("abcd", 4));
        Fragments broken = new Fragments("abc", "123");
        broken.fail = true;
        Scanner failed = new Scanner(broken);
        System.out.println(failed.findWithinHorizon("[0-9]+", 0) + "/" + failed.ioException().getMessage());
        byte[] bytes = "first\n値:35\nlast".getBytes(StandardCharsets.UTF_8);
        try (Scanner stream = new Scanner(new ByteArrayInputStream(bytes), "UTF-8")) {
            System.out.println(stream.findWithinHorizon("値:", 0) + "/" + stream.findInLine("\\d+"));
            System.out.println(stream.findWithinHorizon("last", 0));
        }
    }

    static void failures() {
        Scanner s = new Scanner("abc");
        try { s.findWithinHorizon("a", -1); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        try { s.findWithinHorizon((Pattern)null, -1); }
        catch (NullPointerException expected) { System.out.println("null"); }
        s.close();
        try { s.findInLine((Pattern)null); }
        catch (IllegalStateException e) { System.out.println(e.getMessage()); }
    }

    public static void main(String[] args) {
        text();
        streams();
        failures();
    }
}
