import java.nio.charset.Charset;
import java.nio.charset.CharsetDecoder;
import java.nio.charset.CharsetEncoder;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.Set;

public class CharsetIdProbe {
    // Name equality must never turn a user-defined codec into a built-in.
    static final class SameName extends Charset {
        SameName() { super("UTF-8", new String[]{"custom"}); }
        public boolean contains(Charset other) { return this == other; }
        public CharsetDecoder newDecoder() { throw new UnsupportedOperationException("decoder"); }
        public CharsetEncoder newEncoder() { throw new UnsupportedOperationException("encoder"); }
    }

    static void convert(Charset charset) {
        String text = "Hi\u0000\u20ac\ud83c\udfb6\ud800x";
        byte[] bytes = text.getBytes(charset);
        System.out.println(Arrays.hashCode(bytes));
        System.out.println(new String(bytes, charset).hashCode());
        byte[] malformed = {7, (byte)0xd8, 0, 0, 65, (byte)0xff, 17};
        System.out.println(new String(malformed, 1, 5, charset).hashCode());
        System.out.println(new String(bytes, bytes.length, 0, charset).length());
        bytes[0] ^= 1;
        System.out.println(Arrays.hashCode(text.getBytes(charset)));
    }

    public static void main(String[] args) {
        String[] names = {"UTF8", "UTF-16", "UTF_16BE", "UTF_16LE", "ASCII", "ISO8859_1",
                          "UTF-32", "UTF-32BE", "UTF-32LE", "windows-1252"};
        for (String name : names) {
            Charset charset = Charset.forName(name);
            System.out.println(charset.name());
            convert(charset);
            Set<String> aliases = charset.aliases();
            System.out.println(aliases == charset.aliases());
            convert(charset);
            System.out.println(aliases == charset.aliases());
        }
        System.out.println(StandardCharsets.UTF_8 == Charset.forName("UTF8"));
        Charset custom = new SameName();
        try { "abc".getBytes(custom); }
        catch (UnsupportedOperationException e) { System.out.println(e.getMessage()); }
        try { new String(new byte[]{65}, custom); }
        catch (UnsupportedOperationException e) { System.out.println(e.getMessage()); }
        try { new String(new byte[2], 1, 2, StandardCharsets.UTF_8); }
        catch (StringIndexOutOfBoundsException e) { System.out.println("bounds"); }
        try { "x".getBytes((Charset)null); }
        catch (NullPointerException e) { System.out.println("null"); }
    }
}
