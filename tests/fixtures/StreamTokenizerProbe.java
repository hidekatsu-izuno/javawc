import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.io.Reader;
import java.io.StreamTokenizer;
import java.io.StringReader;
import java.nio.charset.StandardCharsets;
import java.util.Locale;

public class StreamTokenizerProbe {
    private static String visible(String value) {
        if (value == null) return "null";
        StringBuilder result = new StringBuilder();
        for (int i = 0; i < value.length(); i++) {
            char unit = value.charAt(i);
            if (unit < 32 || unit > 126) {
                result.append('[').append(Integer.toHexString(unit)).append(']');
            } else {
                result.append(unit);
            }
        }
        return result.toString();
    }

    private static void dump(String name, StreamTokenizer tokenizer) throws IOException {
        System.out.println(name + ":" + tokenizer);
        int token;
        do {
            token = tokenizer.nextToken();
            System.out.println(token + ":" + tokenizer.ttype + ":" + tokenizer.lineno()
                    + ":" + visible(tokenizer.sval) + ":" + Double.doubleToRawLongBits(tokenizer.nval)
                    + ":" + visible(tokenizer.toString()));
        } while (token != StreamTokenizer.TT_EOF);
    }

    private static final class Counting extends Reader {
        final String text;
        int reads;
        int position;
        int fail = -1;
        Counting(String text) { this.text = text; }

        @Override public int read() throws IOException {
            reads++;
            if (position == fail) {
                fail = -1;
                throw new IOException("read failed");
            }
            return position == text.length() ? -1 : text.charAt(position++);
        }
        @Override public int read(char[] out, int offset, int length) {
            throw new AssertionError("unexpected bulk read");
        }
        @Override public void close() {}
    }

    @SuppressWarnings("deprecation")
    public static void main(String[] arguments) throws Exception {
        dump("defaults", new StreamTokenizer(new StringReader(
                "Hello7 -1.25 -. . -- 2..3 @ É 日 😃 'a\\n\\377\\477' /skip\r\nNext \"end")));

        StreamTokenizer comments = new StreamTokenizer(new StringReader(
                "Start /* a\r\nb\n */ After // hidden\r\n /; Tail #ignore\n'line\r\nlast"));
        comments.ordinaryChar('/');
        comments.commentChar('#');
        comments.slashSlashComments(true);
        comments.slashStarComments(true);
        comments.eolIsSignificant(true);
        dump("comments", comments);

        StreamTokenizer custom = new StreamTokenizer(new StringReader("a-b? c/d\n123 -x 日本語 []"));
        custom.resetSyntax();
        custom.wordChars(33, 300);
        custom.whitespaceChars(-5, ' ');
        custom.ordinaryChars('[', ']');
        custom.commentChar('?');
        custom.ordinaryChar(500);
        custom.quoteChar(-6);
        dump("custom", custom);

        Locale.setDefault(Locale.forLanguageTag("tr-TR"));
        StreamTokenizer lowered = new StreamTokenizer(new StringReader("I İ ALPHABET 123"));
        lowered.lowerCaseMode(true);
        dump("lower", lowered);
        dump("bytes", new StreamTokenizer(new ByteArrayInputStream("éx -5".getBytes(StandardCharsets.ISO_8859_1))));

        Counting source = new Counting("abc?d");
        StreamTokenizer callback = new StreamTokenizer(source);
        callback.pushBack();
        System.out.println("first:" + callback.nextToken() + ":" + source.reads);
        callback.ttype = '!';
        callback.nval = 75.5;
        callback.sval = "stored";
        callback.pushBack();
        System.out.println("pushback:" + callback.nextToken() + ':' + callback.sval + ':' + callback.nval + ':' + source.reads);
        System.out.println("pending:" + callback.nextToken() + ':' + source.reads);
        Counting failure = new Counting("abc next");
        failure.fail = 2;
        StreamTokenizer retry = new StreamTokenizer(failure);
        try {
            retry.nextToken();
        } catch (IOException expected) {
            System.out.println("failure:" + expected.getMessage() + ':' + retry.ttype + ':' + retry.sval + ':' + failure.reads);
        }
        System.out.println("retry:" + retry.nextToken() + ':' + retry.sval + ':' + failure.reads);
        System.out.println("fields:" + StreamTokenizer.class.getField("TT_EOF").getInt(null)
                + ':' + StreamTokenizer.class.getField("ttype").getInt(retry)
                + ':' + StreamTokenizer.class.getField("sval").get(retry));

        for (int failurePosition : new int[]{1, 2}) {
            Counting afterCr = new Counting("\r\n\nX");
            afterCr.fail = failurePosition;
            StreamTokenizer lines = new StreamTokenizer(afterCr);
            lines.eolIsSignificant(true);
            System.out.println("cr:" + lines.nextToken() + ':' + lines.lineno());
            try {
                lines.nextToken();
            } catch (IOException expected) {
                System.out.println("cr-failure:" + lines.ttype + ':' + lines.lineno() + ':' + afterCr.reads);
            }
            System.out.println("cr-retry:" + lines.nextToken() + ':' + lines.lineno() + ':' + afterCr.reads);
        }
    }
}
