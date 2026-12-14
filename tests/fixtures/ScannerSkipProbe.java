import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.nio.CharBuffer;
import java.nio.charset.StandardCharsets;
import java.util.NoSuchElementException;
import java.util.Scanner;
import java.util.regex.MatchResult;
import java.util.regex.Pattern;
import java.util.regex.PatternSyntaxException;

public class ScannerSkipProbe {
    static final class Pieces implements Readable {
        final String[] chunks;
        int reads;
        boolean fail;
        Pieces(String... chunks) { this.chunks = chunks; }

        public int read(CharBuffer output) throws IOException {
            int i = reads++;
            if (i == chunks.length) {
                if (fail) throw new IOException("incomplete");
                return -1;
            }
            output.put(chunks[i]);
            return chunks[i].length();
        }
    }

    static void failure(Scanner s, String expression) {
        try {
            s.skip(expression);
            throw new AssertionError("unexpected match");
        } catch (NoSuchElementException expected) {
            try {
                s.match();
                throw new AssertionError("stale match");
            } catch (IllegalStateException invalidated) {
                System.out.println("no match");
            }
        }
    }

    static void text() {
        Scanner s = new Scanner("  key=123,yes,tail").useDelimiter(",");
        failure(s, "key");
        System.out.println(s.skip(" *") == s);
        Pattern assignment = Pattern.compile("(key)=(\\d+)");
        System.out.println(s.skip(assignment) == s);
        MatchResult m = s.match();
        System.out.println(m.start() + "/" + m.end() + "/" + m.group(1) + "/" + m.group(2));
        s.skip("(?<=3),");
        System.out.println(s.hasNext("yes"));
        s.skip("(?=yes)");
        System.out.println(s.match().start() + "/" + s.match().end() + "/" + s.next());
        failure(s, "^,tail");
        System.out.println("[" + s.nextLine() + "]/" + m.group());
        s.skip("");
        System.out.println(s.match().start() + "/" + s.hasNext());
        failure(s, ".");
        try {
            s.skip((Pattern)null);
        } catch (NullPointerException expected) {
            System.out.println("null");
        }
        try {
            s.skip("(");
        } catch (PatternSyntaxException expected) {
            System.out.println("syntax");
        }
        s.close();
        try {
            s.skip((Pattern)null);
        } catch (IllegalStateException expected) {
            System.out.println(expected.getMessage());
        }
    }

    static void stream() {
        Pieces split = new Pieces("", "ke", "y=12", "345", "6;next", " tail");
        Scanner s = new Scanner(split);
        s.skip(Pattern.compile("key=(\\d+)"));
        System.out.println(s.match().group(1) + "/" + split.reads);
        s.skip(";");
        System.out.println(s.next() + "/" + s.next());

        Pieces exact = new Pieces("abc", "more");
        Scanner literal = new Scanner(exact);
        literal.skip("abc");
        System.out.println(literal.match().group() + "/" + exact.reads);
        System.out.println(literal.next());

        StringBuilder longToken = new StringBuilder("id=");
        for (int i = 0; i < 2300; i++) longToken.append('x');
        longToken.append(" end");
        Scanner longInput = new Scanner(new java.io.StringReader(longToken.toString()));
        longInput.skip("id=").skip("x+");
        System.out.println(longInput.match().group().length() + "/" + longInput.next());

        Pieces missing = new Pieces("bad", " input");
        Scanner fail = new Scanner(missing);
        failure(fail, "ok");
        System.out.println(missing.reads + "/" + fail.nextLine());

        Pieces broken = new Pieces("hello");
        broken.fail = true;
        Scanner partial = new Scanner(broken);
        partial.skip("[a-z]+");
        System.out.println(partial.match().group() + "/" + partial.ioException().getMessage());

        byte[] bytes = "注文番号:123\r\nok".getBytes(StandardCharsets.UTF_8);
        try (Scanner input = new Scanner(new ByteArrayInputStream(bytes), "UTF-8")) {
            input.skip("注文番号:").skip("[0-9]+").skip("\\r?\\n");
            System.out.println(input.next());
        }
    }

    public static void main(String[] args) {
        text();
        stream();
    }
}
