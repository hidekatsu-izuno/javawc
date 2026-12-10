import java.nio.charset.Charset;
import java.nio.charset.CharsetDecoder;
import java.nio.charset.CharsetEncoder;
import java.nio.charset.IllegalCharsetNameException;
import java.util.Set;
import java.util.TreeSet;

public final class CharsetAliasesProbe {
    private static final class TestCharset extends Charset {
        TestCharset(String name, String[] aliases) { super(name, aliases); }
        @Override public boolean contains(Charset other) { return this == other; }
        @Override public CharsetDecoder newDecoder() { throw new UnsupportedOperationException(); }
        @Override public CharsetEncoder newEncoder() { throw new UnsupportedOperationException(); }
    }

    public static void main(String[] args) {
        String[] encodings = {"UTF-8", "UTF-16", "UTF-16BE", "UTF-16LE", "US-ASCII", "ISO-8859-1",
                              "windows-1252", "Shift_JIS", "EUC-JP", "GB18030"};
        for (String encoding : encodings) {
            Charset charset = Charset.forName(encoding);
            Set<String> aliases = charset.aliases();
            System.out.println(charset.name() + ":" + new TreeSet<>(aliases) + ":" + (aliases == charset.aliases()));
        }
        Set<String> aliases = Charset.forName("UTF8").aliases();
        try {
            aliases.add("invalid");
        } catch (UnsupportedOperationException expected) {
            System.out.println(expected.getClass().getSimpleName());
        }
        String[] configured = {"one", "One"};
        Charset custom = new TestCharset("X-Probe", configured);
        configured[0] = "two";
        Set<String> tracked = custom.aliases();
        configured[0] = "three";
        System.out.println(custom.name() + ":" + new TreeSet<>(custom.aliases()) + ":" + (tracked == custom.aliases()));
        try {
            System.out.println(new TestCharset("X-Duplicate", new String[] {"one", "one", "one"}).aliases());
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        System.out.println(new TestCharset("X-NoAliases", null).aliases().isEmpty());
        try {
            new TestCharset("X-Probe", new String[] {"bad alias"});
        } catch (IllegalCharsetNameException expected) {
            System.out.println(expected.getMessage());
        }
    }
}
