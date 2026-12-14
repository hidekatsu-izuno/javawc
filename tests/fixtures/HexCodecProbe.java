import java.io.IOException;
import java.io.UncheckedIOException;
import java.util.Arrays;
import java.util.HexFormat;

public class HexCodecProbe {
    static final class Sink implements Appendable {
        String text = "";
        int remaining;
        Sink(int remaining) { this.remaining = remaining; }
        private void write(String part) throws IOException {
            if (remaining-- == 0) throw new IOException("full");
            text += part;
        }
        public Appendable append(char value) throws IOException {
            write("C" + value);
            return this;
        }
        public Appendable append(CharSequence value) throws IOException {
            write("S(" + value + ")");
            return this;
        }
        public Appendable append(CharSequence value, int from, int to) {
            throw new AssertionError();
        }
    }

    static void parse(HexFormat format, String text) {
        try {
            System.out.println(Arrays.toString(format.parseHex(text)));
        } catch (IllegalArgumentException error) {
            System.out.println(error);
        }
    }

    public static void main(String[] args) {
        byte[] data = {0, 10, 112, -1, -128};
        HexFormat basic = HexFormat.of();
        HexFormat styled = HexFormat.ofDelimiter(":").withPrefix("[").withSuffix("]").withUpperCase();
        for (HexFormat hex : new HexFormat[] {basic, styled, HexFormat.ofDelimiter(":"), HexFormat.ofDelimiter("🌟"),
                HexFormat.ofDelimiter("é"), HexFormat.ofDelimiter("--"), HexFormat.of().withPrefix("0x")}) {
            String value = hex.formatHex(data);
            System.out.println(Arrays.toString(hex.parseHex(value)));
            StringBuilder sequence = new StringBuilder("X").append(value).append("Z");
            System.out.println(Arrays.toString(hex.parseHex(sequence, 1, value.length() + 1)));
            System.out.println(Arrays.toString(hex.parseHex(sequence.toString().toCharArray(), 1, value.length() + 1)));
            System.out.println(hex.parseHex("").length);
            Sink sink = new Sink(100);
            System.out.println(hex.formatHex(sink, data, 1, 3) == sink);
            System.out.println(hex.formatHex(sink, data, 4, 4) == sink);
            System.out.println(hex.toHexDigits(sink, (byte) -3) == sink);
            System.out.println(sink.text);
            StringBuilder output = new StringBuilder();
            System.out.println(hex.formatHex(output, data) == output);
            System.out.println(output);
        }
        for (String value : new String[] {"123", "ff00ABcd", "x1", "0Z", "a１"}) parse(basic, value);
        for (String value : new String[] {"[AB]:[ef]", "[ff]:[00", "[ab];[00]", "(00]", "[ff)",
                "[01]\n[02]", "[01]\r[02]", "[00]:[Zz]"}) parse(styled, value);
        for (int remaining : new int[] {0, 1, 2, 3, 4}) {
            Sink sink = new Sink(remaining);
            try {
                styled.formatHex(sink, data);
                throw new AssertionError();
            } catch (UncheckedIOException error) {
                System.out.println(sink.text + "/" + error.getMessage() + "/" + error.getCause().getMessage());
            }
        }
        try { basic.parseHex("22", 0, 4); } catch (IndexOutOfBoundsException error) { System.out.println(error); }
        try { basic.parseHex(new char[0], 1, 0); } catch (IndexOutOfBoundsException error) { System.out.println(error); }
        try { basic.formatHex(new Sink(10), data, -1, 3); } catch (IndexOutOfBoundsException error) { System.out.println(error); }
        try { basic.parseHex((char[]) null, 0, 0); } catch (NullPointerException error) { System.out.println(error.getMessage()); }
        try { basic.parseHex((String) null, 0, 0); } catch (NullPointerException error) { System.out.println(error.getMessage()); }
        try { basic.formatHex(null, data, 0, 0); } catch (NullPointerException error) { System.out.println(error.getMessage()); }
    }
}
