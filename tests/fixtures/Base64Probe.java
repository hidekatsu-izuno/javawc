import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.Base64;

public class Base64Probe {
    public static void main(String[] args) {
        Base64.Encoder basic = Base64.getEncoder();
        Base64.Encoder url = Base64.getUrlEncoder();
        Base64.Decoder decoder = Base64.getDecoder();
        Base64.Decoder urlDecoder = Base64.getUrlDecoder();
        Base64.Decoder mimeDecoder = Base64.getMimeDecoder();
        byte[] value = {(byte) 255, (byte) 239, 17, 42, (byte) 128};
        String standard = basic.encodeToString(value);
        String safe = url.withoutPadding().encodeToString(value);
        System.out.println("dialects=" + standard + "|" + safe + "|" + basic.encodeToString(new byte[0]));
        System.out.println("roundtrips=" + Arrays.toString(decoder.decode(standard))
                + "|" + Arrays.toString(urlDecoder.decode(safe)));
        System.out.println("padding=" + basic.withoutPadding().encodeToString(ascii("f")) + "|"
                + basic.withoutPadding().encodeToString(ascii("fo")) + "|"
                + basic.withoutPadding().encodeToString(ascii("foo")));

        byte[] separator = {(byte) 233, '!'};
        Base64.Encoder custom = Base64.getMimeEncoder(7, separator);
        System.out.println("custom=" + custom.encodeToString(ascii("abcdefg")) + "|"
                + custom.withoutPadding().encodeToString(ascii("abcdefg")));
        separator[1] = '#';
        System.out.println("changed=" + custom.encodeToString(ascii("abcdefg")));
        System.out.println("short-lines=" + Base64.getMimeEncoder(3, ascii("-_!")).encodeToString(value));
        System.out.println("empty-separator=" + Base64.getMimeEncoder(4, new byte[0]).encodeToString(value));
        byte[] longInput = new byte[64];
        for (int index = 0; index < longInput.length; index++) {
            longInput[index] = (byte) index;
        }
        String folded = Base64.getMimeEncoder().encodeToString(longInput);
        System.out.println("mime=" + folded.replace("\r\n", "|") + "|"
                + Arrays.equals(mimeDecoder.decode(folded), longInput));
        System.out.println("ignored=" + Arrays.toString(mimeDecoder.decode("Y!W\rJ$\n j")) + "|"
                + Arrays.toString(mimeDecoder.decode("YQ==\u2603=")));

        byte[] target = new byte[10];
        System.out.println("encode-into=" + basic.encode(ascii("foo"), target) + "|" + Arrays.toString(target));
        System.out.println("decode-into=" + decoder.decode(ascii("Zm9v"), target) + "|" + Arrays.toString(target));
        byte[] aliased = ascii("Zm9v");
        System.out.println("alias=" + decoder.decode(aliased, aliased) + "|" + Arrays.toString(aliased));
        byte[] small = {9, 9};
        failure("short-encode", () -> basic.encode(ascii("abc"), small));
        failure("short-decode", () -> decoder.decode(ascii("YWJj"), small));
        System.out.println("small=" + Arrays.toString(small));
        byte[] malformed = {9, 9, 9, 9, 9, 9};
        failure("partial-decode", () -> decoder.decode(ascii("YWJjZ?=="), malformed));
        System.out.println("partial=" + Arrays.toString(malformed));

        failure("basic rejects URL", () -> decoder.decode("-_"));
        failure("URL rejects basic", () -> urlDecoder.decode("+/"));
        failure("basic rejects newline", () -> decoder.decode("YQ\n=="));
        failure("single digit", () -> decoder.decode("Z"));
        failure("dangling digit", () -> decoder.decode("Zm9vZ"));
        failure("missing padding", () -> decoder.decode("Zg="));
        failure("stray padding", () -> decoder.decode("=="));
        failure("incorrect ending", () -> decoder.decode("Zg==A"));
        failure("MIME alphabet after padding", () -> mimeDecoder.decode("Zg==?!A"));
        failure("MIME padding gap", () -> mimeDecoder.decode("Zg=\n="));
        failure("Latin-1 invalid", () -> decoder.decode("YQ\u00e9=="));
        failure("replacement invalid", () -> decoder.decode("YQ\ud83d\ude00=="));
        failure("separator padding", () -> Base64.getMimeEncoder(0, ascii("=")));
        failure("separator alphabet", () -> Base64.getMimeEncoder(9, ascii("A")));
        failure("null separator", () -> Base64.getMimeEncoder(0, null));
        failure("null source", () -> decoder.decode((String) null));
        failure("null destination", () -> decoder.decode(ascii("YQ=="), null));

        ByteBuffer source = ByteBuffer.wrap(ascii("_foo!"));
        source.position(1);
        source.limit(4);
        source.mark();
        ByteBuffer encoded = basic.encode(source);
        System.out.println("buffer-encode=" + source.position() + "|" + source.limit() + "|" + describe(encoded));
        source.reset();
        System.out.println("buffer-mark=" + source.position());

        ByteBuffer direct = ByteBuffer.allocateDirect(10);
        direct.put(ascii("xxZm9ve"));
        direct.flip();
        direct.position(2);
        direct.limit(6);
        ByteBuffer readonly = direct.asReadOnlyBuffer();
        System.out.println("direct-readonly=" + describe(decoder.decode(readonly)) + "|" + readonly.position());

        ByteBuffer parent = ByteBuffer.wrap(ascii("xxxZg==Ayy"));
        parent.position(2);
        ByteBuffer invalid = parent.slice();
        invalid.position(1);
        invalid.limit(6);
        invalid.mark();
        failure("invalid slice", () -> decoder.decode(invalid));
        System.out.println("retained=" + invalid.position() + "|" + invalid.limit());
        invalid.reset();
        System.out.println("retained-mark=" + invalid.position());
    }

    private static byte[] ascii(String text) {
        return text.getBytes(StandardCharsets.US_ASCII);
    }

    private static String describe(ByteBuffer buffer) {
        return buffer.position() + ":" + buffer.limit() + ":" + buffer.capacity() + ":"
                + buffer.isDirect() + ":" + buffer.isReadOnly() + ":" + Arrays.toString(buffer.array());
    }

    private static void failure(String label, Runnable action) {
        try {
            action.run();
            System.out.println(label + " accepted");
        } catch (IllegalArgumentException expected) {
            System.out.println(label + " rejected: " + expected.getMessage());
        } catch (NullPointerException expected) {
            System.out.println(label + " null");
        }
    }
}
