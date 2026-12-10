import java.nio.charset.*;

public final class CharsetLookupProbe {
    private static void find(String name) {
        try {
            Charset charset = Charset.forName(name);
            System.out.println("found:" + charset.name() + ":" + Charset.isSupported(name));
        } catch (UnsupportedCharsetException error) {
            System.out.println("unsupported:" + (error.getCharsetName() == name) + ":" + error.getMessage()
                + ":" + Charset.isSupported(name));
        }
    }

    private static void invalid(String name, boolean testingSupport) {
        try {
            if (testingSupport) Charset.isSupported(name);
            else Charset.forName(name);
        } catch (IllegalCharsetNameException e) {
            System.out.println("invalid:" + (e.getCharsetName() == name) + ":" + e.getMessage());
        } catch (IllegalArgumentException e) {
            System.out.println("argument:" + e.getMessage());
        }
    }

    public static void main(String[] args) {
        find("UTF8");
        find("uS-aScIi");
        find("ISO-8859-1");
        find("UTF-16LE");
        System.out.println("constants:" + (Charset.forName("utf-8") == StandardCharsets.UTF_8) + ":" +
            (Charset.forName("UTF_16BE") == StandardCharsets.UTF_16BE));
        find("No.Such+Charset_1:0");
        invalid("", false);
        invalid(" UTF-8", true);
        invalid("UTF-8 ", false);
        invalid("-utf8", false);
        invalid("UTF/8", true);
        invalid("uβ", false);
        invalid(null, false);
        invalid(null, true);
        UnsupportedCharsetException unsupported = new UnsupportedCharsetException(null);
        IllegalCharsetNameException malformed = new IllegalCharsetNameException(null);
        Throwable cause = new IllegalStateException("cause");
        System.out.println("constructor:" + (unsupported.getCharsetName() == null) + ":" +
            unsupported.getMessage() + ":" + (malformed.getCharsetName() == null) + ":" +
            malformed.getMessage() + ":" + (unsupported.initCause(cause).getCause() == cause));
    }
}
